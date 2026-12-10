//! Managed llama.cpp engine: BRUNO AI starts `llama-server` processes on
//! demand (one for chat, one for embeddings), stops them when idle, and keeps
//! GGUF models in its own models directory. Works fully offline.

use super::openai::OpenAiCompat;
use super::*;
use futures_util::StreamExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

#[derive(Debug, Clone)]
pub struct ManagedConfig {
    pub server_bin: PathBuf,
    /// Writable per-user models directory.
    pub models_dir: PathBuf,
    /// Extra read-only directories with GGUF files (e.g. /usr/share/bruno-os/models).
    pub system_models_dirs: Vec<PathBuf>,
    pub ctx: u32,
    pub gpu_layers: u32,
    pub idle: Duration,
    /// Catalog id → download URL.
    pub urls: Vec<(String, String)>,
    /// Catalog id → expected SHA-256 (lowercase hex). Empty = not verified.
    pub sha256: Vec<(String, String)>,
}

struct Server {
    child: Child,
    port: u16,
    model: String,
    last_used: Instant,
}

pub struct LlamaManaged {
    cfg: ManagedConfig,
    chat: Mutex<Option<Server>>,
    embed: Mutex<Option<Server>>,
    http: reqwest::Client,
}

/// File name used for a catalog model id: `qwen2.5:1.5b` → `qwen2.5-1.5b.gguf`.
pub fn file_name_for(model: &str) -> String {
    let safe: String = model
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("{}.gguf", safe.trim_matches(['-', '.']))
}

/// Model id shown for a GGUF file (inverse of `file_name_for` for catalog ids).
pub fn model_name_for(file: &Path, known: &[(String, String)]) -> String {
    let fname = file
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    known
        .iter()
        .find(|(id, _)| file_name_for(id) == fname)
        .map(|(id, _)| id.clone())
        .unwrap_or_else(|| fname.trim_end_matches(".gguf").to_string())
}

fn is_gguf(p: &Path) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
        && p.is_file()
}

/// Checks the GGUF magic number.
/// SHA-256 of a file as lowercase hex (streamed; works for multi-GB models).
pub fn sha256_file(p: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn has_gguf_magic(p: &Path) -> bool {
    use std::io::Read;
    let mut b = [0u8; 4];
    std::fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut b))
        .is_ok()
        && &b == b"GGUF"
}

fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?
        .local_addr()?
        .port())
}

impl LlamaManaged {
    pub fn new(cfg: ManagedConfig) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .build()
            .expect("http client");
        Self {
            cfg,
            chat: Mutex::new(None),
            embed: Mutex::new(None),
            http,
        }
    }

    pub fn models_dir(&self) -> &Path {
        &self.cfg.models_dir
    }

    fn all_files(&self) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for d in std::iter::once(&self.cfg.models_dir).chain(self.cfg.system_models_dirs.iter()) {
            if let Ok(rd) = std::fs::read_dir(d) {
                let mut v: Vec<PathBuf> = rd
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| is_gguf(p))
                    .collect();
                v.sort();
                out.extend(v);
            }
        }
        out
    }

    pub fn resolve(&self, model: &str) -> Option<PathBuf> {
        self.all_files().into_iter().find(|f| {
            let n = model_name_for(f, &self.cfg.urls);
            n == model || crate::router::matches(&n, model)
        })
    }

    pub async fn health(&self) -> Result<String> {
        if !self.cfg.server_bin.exists() {
            return Err(ProviderError::Unreachable(format!(
                "{} (not installed)",
                self.cfg.server_bin.display()
            )));
        }
        Ok("llama.cpp (gerenciado)".to_string())
    }

    pub async fn list_models(&self) -> Result<Vec<InstalledModel>> {
        Ok(self
            .all_files()
            .into_iter()
            .map(|f| InstalledModel {
                name: model_name_for(&f, &self.cfg.urls),
                size_bytes: f.metadata().map(|m| m.len()).unwrap_or(0),
            })
            .collect())
    }

    /// Makes sure a server for `model` is running and healthy; returns its base URL.
    async fn ensure(
        &self,
        slot: &Mutex<Option<Server>>,
        model: &str,
        embeddings: bool,
    ) -> Result<String> {
        let mut guard = slot.lock().await;
        if let Some(s) = guard.as_mut() {
            let alive = matches!(s.child.try_wait(), Ok(None));
            if alive && s.model == model {
                s.last_used = Instant::now();
                return Ok(format!("http://127.0.0.1:{}", s.port));
            }
        }
        if let Some(mut old) = guard.take() {
            let _ = old.child.kill().await;
        }
        let path = self
            .resolve(model)
            .ok_or_else(|| ProviderError::ModelMissing(model.to_string()))?;
        let port = free_port().map_err(|e| ProviderError::Engine(e.to_string()))?;
        let mut cmd = Command::new(&self.cfg.server_bin);
        cmd.arg("--model")
            .arg(&path)
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["--ctx-size", &self.cfg.ctx.to_string()])
            .args(["--n-gpu-layers", &self.cfg.gpu_layers.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if embeddings {
            cmd.args(["--embeddings", "--pooling", "mean"]);
        } else {
            cmd.arg("--jinja"); // chat templates with tool calling
        }
        // The engine must not outlive the daemon.
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        tracing::info!(model, port, embeddings, path = %path.display(), "starting llama-server");
        let mut child = cmd.spawn().map_err(|e| {
            ProviderError::Engine(format!(
                "cannot start {}: {e}",
                self.cfg.server_bin.display()
            ))
        })?;
        let stderr = child.stderr.take();
        let tail = std::sync::Arc::new(std::sync::Mutex::new(
            std::collections::VecDeque::<String>::new(),
        ));
        if let Some(err) = stderr {
            let tail = tail.clone();
            tokio::spawn(async move {
                use tokio::io::AsyncBufReadExt;
                let mut lines = tokio::io::BufReader::new(err).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    let mut t = tail.lock().unwrap();
                    if t.len() >= 20 {
                        t.pop_front();
                    }
                    t.push_back(l);
                }
            });
        }
        let base = format!("http://127.0.0.1:{port}");
        let deadline = Instant::now() + Duration::from_secs(300);
        let probe = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(2))
            .build()
            .expect("client");
        loop {
            if let Ok(Some(status)) = child.try_wait() {
                let log = tail
                    .lock()
                    .unwrap()
                    .iter()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(ProviderError::Engine(format!(
                    "llama-server exited ({status}) while loading {model}:\n{log}"
                )));
            }
            if let Ok(r) = probe.get(format!("{base}/health")).send().await {
                if r.status().is_success() {
                    break;
                }
            }
            if Instant::now() > deadline {
                let _ = child.kill().await;
                return Err(ProviderError::Engine(format!("timeout loading {model}")));
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        *guard = Some(Server {
            child,
            port,
            model: model.to_string(),
            last_used: Instant::now(),
        });
        Ok(base)
    }

    pub async fn chat(
        &self,
        req: &ChatRequest,
        tokens: &mpsc::Sender<String>,
    ) -> Result<ChatOutcome> {
        let base = self.ensure(&self.chat, &req.model, false).await?;
        let r = OpenAiCompat::new(&base, None, "llama.cpp", true)
            .chat(req, tokens)
            .await;
        if let Some(s) = self.chat.lock().await.as_mut() {
            s.last_used = Instant::now();
        }
        r
    }

    pub async fn embed(&self, model: &str, input: &[String]) -> Result<Vec<Vec<f32>>> {
        let base = self.ensure(&self.embed, model, true).await?;
        OpenAiCompat::new(&base, None, "llama.cpp", true)
            .embed(model, input)
            .await
    }

    /// Stops engines idle for longer than the configured time (frees RAM/VRAM).
    pub async fn reap_idle(&self) {
        for slot in [&self.chat, &self.embed] {
            let mut g = slot.lock().await;
            if g.as_ref()
                .is_some_and(|s| s.last_used.elapsed() > self.cfg.idle)
            {
                if let Some(mut s) = g.take() {
                    tracing::info!(model = %s.model, "stopping idle llama-server");
                    let _ = s.child.kill().await;
                }
            }
        }
    }

    pub async fn running(&self) -> Vec<String> {
        let mut v = Vec::new();
        for slot in [&self.chat, &self.embed] {
            if let Some(s) = slot.lock().await.as_ref() {
                v.push(s.model.clone());
            }
        }
        v
    }

    /// Downloads a catalog model (resumable).
    pub async fn pull(&self, model: &str, progress: &mpsc::Sender<PullProgress>) -> Result<()> {
        let url = self
            .cfg
            .urls
            .iter()
            .find(|(id, _)| id == model)
            .map(|(_, u)| u.clone())
            .filter(|u| !u.is_empty())
            .ok_or_else(|| ProviderError::Engine(format!("'{model}' is not in the BRUNO AI catalog for llama.cpp; use `bruno models import <file.gguf>`")))?;
        tokio::fs::create_dir_all(&self.cfg.models_dir)
            .await
            .map_err(|e| ProviderError::Engine(e.to_string()))?;
        let dest = self.cfg.models_dir.join(file_name_for(model));
        if dest.exists() {
            let _ = progress
                .send(PullProgress {
                    status: "success".into(),
                    completed: 0,
                    total: 0,
                })
                .await;
            return Ok(());
        }
        let part = dest.with_extension("gguf.part");
        let have = tokio::fs::metadata(&part)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        let mut rb = self.http.get(&url);
        if have > 0 {
            rb = rb.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let resp = rb.send().await?;
        let resumed = resp.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        if !resp.status().is_success() {
            return Err(ProviderError::Engine(format!(
                "download failed: HTTP {}",
                resp.status()
            )));
        }
        let start = if resumed { have } else { 0 };
        let total = resp.content_length().map(|l| l + start).unwrap_or(0);
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&part)
            .await
            .map_err(|e| ProviderError::Engine(e.to_string()))?;
        let mut done = start;
        let mut last = Instant::now() - Duration::from_secs(1);
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            file.write_all(&chunk)
                .await
                .map_err(|e| ProviderError::Engine(e.to_string()))?;
            done += chunk.len() as u64;
            if last.elapsed() > Duration::from_millis(250) {
                last = Instant::now();
                let _ = progress
                    .send(PullProgress {
                        status: format!("baixando {model}"),
                        completed: done,
                        total,
                    })
                    .await;
            }
        }
        file.flush()
            .await
            .map_err(|e| ProviderError::Engine(e.to_string()))?;
        drop(file);
        if total > 0 && done != total {
            return Err(ProviderError::Engine(format!(
                "incomplete download ({done} of {total} bytes); run the command again to resume"
            )));
        }
        if !has_gguf_magic(&part) {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(ProviderError::Engine(
                "downloaded file is not a GGUF model".into(),
            ));
        }
        let expected = self
            .cfg
            .sha256
            .iter()
            .find(|(id, _)| id == model)
            .map(|(_, h)| h.to_ascii_lowercase())
            .filter(|h| !h.is_empty());
        if let Some(expected) = expected {
            let _ = progress
                .send(PullProgress {
                    status: format!("verificando {model}"),
                    completed: done,
                    total,
                })
                .await;
            let path = part.clone();
            let got = tokio::task::spawn_blocking(move || sha256_file(&path))
                .await
                .map_err(|e| ProviderError::Engine(e.to_string()))?
                .map_err(|e| ProviderError::Engine(e.to_string()))?;
            if got != expected {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(ProviderError::Engine(format!(
                    "checksum mismatch for {model} (expected {expected}, got {got}); the file was removed, run the command again"
                )));
            }
        }
        tokio::fs::rename(&part, &dest)
            .await
            .map_err(|e| ProviderError::Engine(e.to_string()))?;
        let _ = progress
            .send(PullProgress {
                status: "success".into(),
                completed: done,
                total: done,
            })
            .await;
        Ok(())
    }

    /// Imports a local GGUF file (e.g. from a USB drive) under `name`.
    pub fn import(&self, src: &Path, name: &str) -> Result<PathBuf> {
        if !has_gguf_magic(src) {
            return Err(ProviderError::Engine(format!(
                "{} is not a GGUF model",
                src.display()
            )));
        }
        std::fs::create_dir_all(&self.cfg.models_dir)
            .map_err(|e| ProviderError::Engine(e.to_string()))?;
        let dest = self.cfg.models_dir.join(file_name_for(name));
        if dest.exists() {
            return Err(ProviderError::Engine(format!(
                "a model named '{name}' already exists"
            )));
        }
        if std::fs::hard_link(src, &dest).is_err() {
            std::fs::copy(src, &dest).map_err(|e| ProviderError::Engine(e.to_string()))?;
        }
        Ok(dest)
    }

    pub fn remove(&self, model: &str) -> Result<bool> {
        match self.resolve(model) {
            Some(p) if p.starts_with(&self.cfg.models_dir) => {
                std::fs::remove_file(&p).map_err(|e| ProviderError::Engine(e.to_string()))?;
                Ok(true)
            }
            Some(_) => Err(ProviderError::Engine(
                "system models cannot be removed".into(),
            )),
            None => Ok(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(dir: &Path) -> ManagedConfig {
        ManagedConfig {
            server_bin: dir.join("missing-llama-server"),
            models_dir: dir.join("models"),
            system_models_dirs: vec![dir.join("sys")],
            ctx: 2048,
            gpu_layers: 0,
            idle: Duration::from_secs(60),
            urls: vec![("qwen2.5:1.5b".into(), "https://example.org/q.gguf".into())],
            sha256: vec![],
        }
    }

    #[test]
    fn names_roundtrip() {
        assert_eq!(file_name_for("qwen2.5:1.5b"), "qwen2.5-1.5b.gguf");
        assert_eq!(file_name_for("../../x"), "x.gguf");
        let known = vec![("qwen2.5:1.5b".to_string(), String::new())];
        assert_eq!(
            model_name_for(Path::new("/m/qwen2.5-1.5b.gguf"), &known),
            "qwen2.5:1.5b"
        );
        assert_eq!(
            model_name_for(Path::new("/m/my-model.gguf"), &known),
            "my-model"
        );
    }

    #[tokio::test]
    async fn import_list_resolve_remove() {
        let d = tempfile::tempdir().unwrap();
        let m = LlamaManaged::new(cfg(d.path()));
        assert!(m.health().await.is_err());
        let src = d.path().join("download.gguf");
        std::fs::write(&src, b"GGUF\x03\x00\x00\x00rest").unwrap();
        let bad = d.path().join("fake.gguf");
        std::fs::write(&bad, b"NOPE").unwrap();
        assert!(m.import(&bad, "x").is_err());
        m.import(&src, "qwen2.5:1.5b").unwrap();
        assert!(m.import(&src, "qwen2.5:1.5b").is_err());
        std::fs::create_dir_all(d.path().join("sys")).unwrap();
        std::fs::write(d.path().join("sys/tiny.gguf"), b"GGUF").unwrap();
        let names: Vec<_> = m
            .list_models()
            .await
            .unwrap()
            .into_iter()
            .map(|x| x.name)
            .collect();
        assert_eq!(names, vec!["qwen2.5:1.5b", "tiny"]);
        assert!(m.resolve("qwen2.5:1.5b").is_some());
        assert!(m.remove("tiny").is_err());
        assert!(m.remove("qwen2.5:1.5b").unwrap());
        assert!(m.resolve("qwen2.5:1.5b").is_none());
    }

    #[tokio::test]
    async fn missing_binary_or_model_errors() {
        let d = tempfile::tempdir().unwrap();
        let m = LlamaManaged::new(cfg(d.path()));
        let req = ChatRequest {
            model: "nope".into(),
            messages: vec![],
            tools: vec![],
            num_ctx: 512,
            temperature: None,
        };
        let (tx, _rx) = mpsc::channel(1);
        assert!(matches!(
            m.chat(&req, &tx).await,
            Err(ProviderError::ModelMissing(_))
        ));
        let (ptx, _prx) = mpsc::channel(1);
        assert!(m.pull("not-in-catalog", &ptx).await.is_err());
    }

    #[test]
    fn sha256_of_known_content() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("abc");
        std::fs::write(&f, b"abc").unwrap();
        assert_eq!(
            sha256_file(&f).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    /// Serves `body` once per connection on a loopback port; returns the URL.
    async fn serve_once(body: Vec<u8>) -> String {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            while let Ok((mut s, _)) = l.accept().await {
                let mut buf = [0u8; 4096];
                let _ = s.read(&mut buf).await;
                let head = format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
            }
        });
        format!("http://{addr}/m.gguf")
    }

    async fn pull_with_hash(expected: &str) -> (Result<()>, PathBuf) {
        let dir = tempfile::tempdir().unwrap().keep();
        let mut body = b"GGUF".to_vec();
        body.extend_from_slice(&[0u8; 1024]);
        let url = serve_once(body).await;
        let mut c = cfg(&dir);
        c.urls = vec![("tiny".into(), url)];
        c.sha256 = vec![("tiny".into(), expected.into())];
        let m = LlamaManaged {
            http: reqwest::Client::builder().no_proxy().build().unwrap(),
            ..LlamaManaged::new(c)
        };
        let (tx, mut rx) = mpsc::channel(64);
        tokio::spawn(async move { while rx.recv().await.is_some() {} });
        let r = m.pull("tiny", &tx).await;
        (r, dir.join("models"))
    }

    #[tokio::test]
    async fn pull_verifies_checksum() {
        let mut body = b"GGUF".to_vec();
        body.extend_from_slice(&[0u8; 1024]);
        let good = {
            use sha2::{Digest, Sha256};
            Sha256::digest(&body)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        let (ok, models) = pull_with_hash(&good.to_uppercase()).await;
        assert!(ok.is_ok(), "{ok:?}");
        assert!(models.join("tiny.gguf").is_file());

        let (bad, models) = pull_with_hash(&"0".repeat(64)).await;
        let err = bad.unwrap_err().to_string();
        assert!(err.contains("checksum mismatch"), "{err}");
        assert!(!models.join("tiny.gguf").exists());
        assert!(!models.join("tiny.gguf.part").exists());
    }
}
