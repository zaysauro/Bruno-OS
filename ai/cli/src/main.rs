//! `bruno` — command-line client for BRUNO AI.

use anyhow::{bail, Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

#[derive(Parser)]
#[command(
    name = "bruno",
    version,
    about = "BRUNO OS — assistente de IA no terminal"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum Mode {
    Local,
    Online,
    Auto,
}

#[derive(Subcommand)]
enum Cmd {
    /// Estado do serviço, do motor de IA e dos modelos.
    Status,
    /// Conversar com a IA (sem mensagem: modo interativo).
    Chat {
        message: Vec<String>,
        #[arg(long, value_enum, default_value = "auto")]
        mode: Mode,
        #[arg(long)]
        model: Option<String>,
        /// Continuar uma conversa existente.
        #[arg(long)]
        conversation: Option<String>,
        /// Não oferecer ferramentas à IA.
        #[arg(long)]
        no_tools: bool,
    },
    /// Hardware detectado e perfil recomendado.
    Hardware,
    /// Gerenciar modelos de IA.
    Models {
        #[command(subcommand)]
        cmd: ModelsCmd,
    },
    /// Baixar os modelos do perfil recomendado (configuração inicial).
    Setup {
        /// lite, standard ou advanced (padrão: recomendado para este hardware).
        #[arg(long)]
        profile: Option<String>,
    },
    /// Guardar um fato na memória de longo prazo.
    Remember { fact: Vec<String> },
    /// Ver ou apagar a memória.
    Memory {
        #[command(subcommand)]
        cmd: MemoryCmd,
    },
    /// Indexar uma pasta ou arquivo para pesquisa por conteúdo.
    Index { path: String },
    /// Pesquisar nos documentos indexados.
    Search { query: Vec<String> },
    /// Tarefas de escrita: proofread, rewrite, summarize, expand, continue, outline, chapter, article, translate, title.
    Write {
        task: String,
        /// Arquivo de entrada (padrão: entrada padrão).
        #[arg(long, short)]
        file: Option<String>,
        /// Orientações (tom, público, idioma, tema…).
        #[arg(long, short)]
        instructions: Option<String>,
    },
    /// Ações aguardando sua confirmação.
    Actions {
        #[command(subcommand)]
        cmd: Option<ActionsCmd>,
    },
    /// Registro de auditoria das ferramentas da IA.
    Audit {
        #[arg(long, default_value_t = 30)]
        limit: usize,
    },
}

#[derive(Subcommand)]
enum ModelsCmd {
    /// Modelos instalados.
    List,
    /// Baixar um modelo.
    Pull { model: String },
    /// Catálogo e perfis.
    Catalog,
    /// Importar um arquivo GGUF (por exemplo, de um pendrive) — uso offline.
    Import {
        file: String,
        /// Nome do modelo (ex.: qwen2.5:7b). Padrão: nome do arquivo.
        #[arg(long)]
        name: Option<String>,
    },
    /// Remover um modelo baixado.
    Remove { name: String },
}

#[derive(Subcommand)]
enum MemoryCmd {
    List,
    Forget { id: i64 },
    Conversations,
}

#[derive(Subcommand)]
enum ActionsCmd {
    Confirm { id: String },
    Reject { id: String },
}

struct Client {
    base: String,
    token: String,
    http: reqwest::Client,
}

impl Client {
    fn discover() -> Result<Self> {
        let rt = bruno_core::paths::runtime_dir();
        let base = std::env::var("BRUNO_AI_URL")
            .ok()
            .or_else(|| std::fs::read_to_string(rt.join("ai-endpoint")).ok())
            .map(|s| s.trim().to_string())
            .context(
                "BRUNO AI não está em execução. Inicie com: systemctl --user start bruno-ai",
            )?;
        let token = std::env::var("BRUNO_AI_TOKEN")
            .ok()
            .or_else(|| std::fs::read_to_string(rt.join("ai-token")).ok())
            .map(|s| s.trim().to_string())
            .context("token do BRUNO AI não encontrado")?;
        Ok(Self {
            base,
            token,
            http: reqwest::Client::builder().no_proxy().build()?,
        })
    }

    async fn send(&self, rb: reqwest::RequestBuilder) -> Result<reqwest::Response> {
        let r = rb
            .bearer_auth(&self.token)
            .send()
            .await
            .context("não foi possível falar com o BRUNO AI")?;
        if !r.status().is_success() {
            let s = r.status();
            let body: Value = r.json().await.unwrap_or(json!({}));
            bail!("{s}: {}", body["error"].as_str().unwrap_or("erro"));
        }
        Ok(r)
    }

    async fn get(&self, path: &str) -> Result<Value> {
        Ok(self
            .send(self.http.get(format!("{}{path}", self.base)))
            .await?
            .json()
            .await?)
    }

    async fn post(&self, path: &str, body: Value) -> Result<Value> {
        Ok(self
            .send(self.http.post(format!("{}{path}", self.base)).json(&body))
            .await?
            .json()
            .await?)
    }

    async fn delete(&self, path: &str) -> Result<Value> {
        Ok(self
            .send(self.http.delete(format!("{}{path}", self.base)))
            .await?
            .json()
            .await?)
    }

    /// POSTs and calls `f` for every NDJSON line of the response.
    async fn stream(
        &self,
        path: &str,
        body: Value,
        mut f: impl FnMut(Value) -> Result<()>,
    ) -> Result<()> {
        let r = self
            .send(self.http.post(format!("{}{path}", self.base)).json(&body))
            .await?;
        let mut s = r.bytes_stream();
        let mut buf = Vec::new();
        while let Some(chunk) = s.next().await {
            buf.extend_from_slice(&chunk?);
            while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                if let Ok(v) = serde_json::from_slice::<Value>(&line) {
                    f(v)?;
                }
            }
        }
        Ok(())
    }
}

fn gib(b: u64) -> String {
    format!("{:.1} GiB", b as f64 / 1073741824.0)
}

/// Prints chat events; returns the conversation id.
async fn run_chat(c: &Client, body: Value) -> Result<Option<String>> {
    let mut conv = None;
    let mut out = std::io::stdout();
    let mut error = None;
    c.stream("/v1/chat", body, |ev| {
        match ev["type"].as_str().unwrap_or("") {
            "start" => conv = ev["conversation_id"].as_str().map(String::from),
            "token" => {
                print!("{}", ev["text"].as_str().unwrap_or(""));
                out.flush()?;
            }
            "tool" => eprintln!(
                "\n  ⚙ {} → {}",
                ev["name"].as_str().unwrap_or(""),
                ev["status"].as_str().unwrap_or("")
            ),
            "confirm" => eprintln!(
                "\n  ⚠ Confirmação necessária: {}\n    bruno actions confirm {}",
                ev["summary"].as_str().unwrap_or(""),
                ev["id"].as_str().unwrap_or("")
            ),
            "error" => error = ev["message"].as_str().map(String::from),
            _ => {}
        }
        Ok(())
    })
    .await?;
    println!();
    if let Some(e) = error {
        bail!(e);
    }
    Ok(conv)
}

async fn pull(c: &Client, model: &str) -> Result<()> {
    let mut last = String::new();
    let mut failed = None;
    c.stream("/v1/models/pull", json!({ "model": model }), |v| {
        if let Some(e) = v["error"].as_str() {
            failed = Some(e.to_string());
        }
        let status = v["status"].as_str().unwrap_or("");
        let (done, total) = (
            v["completed"].as_u64().unwrap_or(0),
            v["total"].as_u64().unwrap_or(0),
        );
        if total > 0 {
            eprint!(
                "\r  {model}: {status} {:.0}% ({} / {})      ",
                done as f64 * 100.0 / total as f64,
                gib(done),
                gib(total)
            );
        } else if status != last {
            eprint!("\r  {model}: {status}                              ");
        }
        last = status.to_string();
        Ok(())
    })
    .await?;
    eprintln!();
    match failed {
        Some(e) => bail!("falha ao baixar {model}: {e}"),
        None => Ok(()),
    }
}

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("erro: {e:#}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let c = Client::discover()?;
    match cli.cmd {
        Cmd::Status => {
            let s = c.get("/v1/status").await?;
            println!("BRUNO AI {}", s["version"].as_str().unwrap_or("?"));
            match s["engine_ok"].as_bool() {
                Some(true) => println!(
                    "Motor:     {} ({})",
                    s["engine"].as_str().unwrap_or(""),
                    s["engine_version"].as_str().unwrap_or("")
                ),
                _ => println!(
                    "Motor:     {} — indisponível: {}",
                    s["engine"].as_str().unwrap_or(""),
                    s["engine_error"].as_str().unwrap_or("")
                ),
            }
            println!(
                "Internet:  {}",
                if s["online"] == true {
                    "conectado"
                } else {
                    "offline"
                }
            );
            println!(
                "Perfil:    {} — {}",
                s["profile"]["name"].as_str().unwrap_or(""),
                s["profile"]["chat"].as_str().unwrap_or("")
            );
            println!(
                "Recomendado: {} ({})",
                s["recommendation"]["profile"].as_str().unwrap_or(""),
                s["recommendation"]["reason"].as_str().unwrap_or("")
            );
            let models = s["installed_models"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            if models.is_empty() {
                println!("Modelos:   nenhum instalado — execute `bruno setup`");
            } else {
                println!(
                    "Modelos:   {}",
                    models
                        .iter()
                        .filter_map(|m| m["name"].as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            if s["pending_actions"].as_u64().unwrap_or(0) > 0 {
                println!(
                    "Pendentes: {} ação(ões) — `bruno actions`",
                    s["pending_actions"]
                );
            }
        }
        Cmd::Chat {
            message,
            mode,
            model,
            conversation,
            no_tools,
        } => {
            let mode = match mode {
                Mode::Local => "local",
                Mode::Online => "online",
                Mode::Auto => "auto",
            };
            let mut conv = conversation;
            if !message.is_empty() {
                run_chat(&c, json!({ "message": message.join(" "), "mode": mode, "model": model, "conversation_id": conv, "use_tools": !no_tools })).await?;
                return Ok(());
            }
            eprintln!("BRUNO AI — digite sua mensagem (Ctrl+D para sair)");
            let stdin = std::io::stdin();
            loop {
                eprint!("\n› ");
                let mut line = String::new();
                if stdin.lock().read_line(&mut line)? == 0 {
                    break;
                }
                if line.trim().is_empty() {
                    continue;
                }
                match run_chat(&c, json!({ "message": line.trim(), "mode": mode, "model": model, "conversation_id": conv, "use_tools": !no_tools })).await {
                    Ok(id) => conv = id.or(conv),
                    Err(e) => eprintln!("erro: {e}"),
                }
            }
        }
        Cmd::Hardware => {
            let h = c.get("/v1/hardware").await?;
            let hw = &h["hardware"];
            println!(
                "CPU:    {} ({} threads, AVX2: {})",
                hw["cpu_model"].as_str().unwrap_or(""),
                hw["cpu_threads"],
                hw["avx2"]
            );
            println!(
                "RAM:    {} total, {} disponível",
                gib(hw["mem_total_bytes"].as_u64().unwrap_or(0)),
                gib(hw["mem_available_bytes"].as_u64().unwrap_or(0))
            );
            for g in hw["gpus"].as_array().into_iter().flatten() {
                println!(
                    "GPU:    {} {} {}",
                    g["card"].as_str().unwrap_or(""),
                    g["vendor"].as_str().unwrap_or(""),
                    g["vram_bytes"].as_u64().map(gib).unwrap_or_default()
                );
            }
            if let Some(d) = hw["disk_free_bytes"].as_u64() {
                println!("Disco:  {} livre", gib(d));
            }
            let r = &h["recommendation"];
            println!(
                "\nPerfil recomendado: {} — {} (download ≈ {} MiB{})",
                r["profile"].as_str().unwrap_or("").to_uppercase(),
                r["reason"].as_str().unwrap_or(""),
                r["download_mib"],
                if r["fits_disk"] == true {
                    ""
                } else {
                    ", ESPAÇO EM DISCO INSUFICIENTE"
                }
            );
        }
        Cmd::Models { cmd } => match cmd {
            ModelsCmd::List => {
                let m = c.get("/v1/models").await?;
                for x in m["models"].as_array().into_iter().flatten() {
                    println!(
                        "{:<32} {}",
                        x["name"].as_str().unwrap_or(""),
                        gib(x["size_bytes"].as_u64().unwrap_or(0))
                    );
                }
            }
            ModelsCmd::Pull { model } => pull(&c, &model).await?,
            ModelsCmd::Import { file, name } => {
                let abs =
                    std::fs::canonicalize(&file).with_context(|| format!("{file} não existe"))?;
                let name = name.unwrap_or_else(|| {
                    abs.file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                });
                let r = c
                    .post("/v1/models/import", json!({ "path": abs, "name": name }))
                    .await?;
                println!(
                    "Modelo importado: {} → {}",
                    r["imported"].as_str().unwrap_or(""),
                    r["path"].as_str().unwrap_or("")
                );
            }
            ModelsCmd::Remove { name } => {
                let r = c.post("/v1/models/remove", json!({ "name": name })).await?;
                println!(
                    "{}",
                    if r["removed"] == true {
                        "Removido."
                    } else {
                        "Modelo não encontrado."
                    }
                );
            }
            ModelsCmd::Catalog => {
                let p = c.get("/v1/profiles").await?;
                for pr in p["profiles"].as_array().into_iter().flatten() {
                    let mark = if pr["id"] == p["active"] { "●" } else { " " };
                    println!(
                        "{mark} {:<9} chat: {:<14} embed: {:<18} {}",
                        pr["name"].as_str().unwrap_or(""),
                        pr["chat"].as_str().unwrap_or(""),
                        pr["embed"].as_str().unwrap_or(""),
                        pr["description"].as_str().unwrap_or("")
                    );
                }
            }
        },
        Cmd::Setup { profile } => {
            let p = c.get("/v1/profiles").await?;
            let id = profile.unwrap_or_else(|| {
                p["recommendation"]["profile"]
                    .as_str()
                    .unwrap_or("lite")
                    .to_string()
            });
            let pr = p["profiles"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|x| x["id"] == id.as_str())
                .cloned()
                .context("perfil desconhecido")?;
            println!(
                "Perfil {}: baixando {} e {}",
                pr["name"].as_str().unwrap_or(""),
                pr["chat"].as_str().unwrap_or(""),
                pr["embed"].as_str().unwrap_or("")
            );
            for m in [
                pr["chat"].as_str().unwrap_or(""),
                pr["embed"].as_str().unwrap_or(""),
            ] {
                pull(&c, m).await?;
            }
            println!("Pronto. Experimente: bruno chat \"Olá!\"");
        }
        Cmd::Remember { fact } => {
            let r = c
                .post("/v1/memory/facts", json!({ "content": fact.join(" ") }))
                .await?;
            println!("Memorizado (#{}).", r["id"]);
        }
        Cmd::Memory { cmd } => match cmd {
            MemoryCmd::List => {
                for f in c.get("/v1/memory/facts").await?["facts"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    println!("#{:<4} {}", f["id"], f["content"].as_str().unwrap_or(""));
                }
            }
            MemoryCmd::Forget { id } => println!(
                "{}",
                if c.delete(&format!("/v1/memory/facts/{id}")).await?["deleted"] == true {
                    "Esquecido."
                } else {
                    "Não encontrado."
                }
            ),
            MemoryCmd::Conversations => {
                for cv in c.get("/v1/conversations").await?["conversations"]
                    .as_array()
                    .into_iter()
                    .flatten()
                {
                    println!(
                        "{}  {}  {}",
                        cv["id"].as_str().unwrap_or(""),
                        cv["updated"].as_str().unwrap_or("").get(..16).unwrap_or(""),
                        cv["title"].as_str().unwrap_or("")
                    );
                }
            }
        },
        Cmd::Index { path } => {
            let abs = std::fs::canonicalize(&path).with_context(|| format!("{path} não existe"))?;
            let r = c
                .post("/v1/documents/index", json!({ "path": abs }))
                .await?;
            println!(
                "Indexados: {}, sem alterações: {}, busca semântica: {}",
                r["indexed"],
                r["unchanged"],
                if r["embedded"] == true {
                    "sim"
                } else {
                    "não (apenas palavras-chave)"
                }
            );
            for s in r["skipped"].as_array().into_iter().flatten() {
                println!("  ignorado: {}", s.as_str().unwrap_or(""));
            }
        }
        Cmd::Search { query } => {
            let r = c
                .post("/v1/documents/search", json!({ "query": query.join(" ") }))
                .await?;
            for h in r["hits"].as_array().into_iter().flatten() {
                let t: String = h["text"].as_str().unwrap_or("").chars().take(160).collect();
                println!(
                    "{} [{}]\n    {}\n",
                    h["path"].as_str().unwrap_or(""),
                    h["chunk"],
                    t.replace('\n', " ")
                );
            }
        }
        Cmd::Write {
            task,
            file,
            instructions,
        } => {
            let text = match file {
                Some(f) => std::fs::read_to_string(&f)?,
                None if instructions.is_some() && atty_stdin() => String::new(),
                None => {
                    let mut s = String::new();
                    std::io::Read::read_to_string(&mut std::io::stdin(), &mut s)?;
                    s
                }
            };
            let mut error = None;
            c.stream("/v1/write", json!({ "task": task, "text": text, "instructions": instructions.unwrap_or_default() }), |ev| {
                match ev["type"].as_str() {
                    Some("token") => {
                        print!("{}", ev["text"].as_str().unwrap_or(""));
                        std::io::stdout().flush()?;
                    }
                    Some("error") => error = ev["message"].as_str().map(String::from),
                    _ => {}
                }
                Ok(())
            })
            .await?;
            println!();
            if let Some(e) = error {
                bail!(e);
            }
        }
        Cmd::Actions { cmd } => match cmd {
            None => {
                let a = c.get("/v1/actions").await?;
                let list = a["actions"].as_array().cloned().unwrap_or_default();
                if list.is_empty() {
                    println!("Nenhuma ação pendente.");
                }
                for x in list {
                    println!(
                        "{}  {}",
                        x["id"].as_str().unwrap_or(""),
                        x["summary"].as_str().unwrap_or("")
                    );
                }
            }
            Some(ActionsCmd::Confirm { id }) => {
                let r = c
                    .post(&format!("/v1/actions/{id}/confirm"), json!({}))
                    .await?;
                println!(
                    "{}: {}",
                    r["result"]["status"].as_str().unwrap_or(""),
                    r["result"]["output"].as_str().unwrap_or("")
                );
            }
            Some(ActionsCmd::Reject { id }) => {
                c.post(&format!("/v1/actions/{id}/reject"), json!({}))
                    .await?;
                println!("Ação descartada.");
            }
        },
        Cmd::Audit { limit } => {
            for e in c.get(&format!("/v1/audit?limit={limit}")).await?["entries"]
                .as_array()
                .into_iter()
                .flatten()
            {
                let detail: String = e["detail"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(70)
                    .collect();
                println!(
                    "{} {:<15} {:<16} {:<9} {:<8} {}",
                    e["ts"].as_str().unwrap_or("").get(..19).unwrap_or(""),
                    e["actor"].as_str().unwrap_or(""),
                    e["action"].as_str().unwrap_or(""),
                    e["decision"].as_str().unwrap_or(""),
                    e["outcome"].as_str().unwrap_or(""),
                    detail
                );
            }
        }
    }
    Ok(())
}

fn atty_stdin() -> bool {
    use std::io::IsTerminal;
    std::io::stdin().is_terminal()
}
