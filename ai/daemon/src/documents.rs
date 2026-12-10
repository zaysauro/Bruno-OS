//! Text extraction and chunking for documents the AI reads or indexes.

use anyhow::{bail, Context, Result};
use std::io::Read;
use std::path::Path;
use std::process::Command;

/// Maximum bytes read from a plain-text file.
const MAX_TEXT_BYTES: u64 = 4 * 1024 * 1024;

pub const TEXT_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "rst", "csv", "tsv", "json", "toml", "yaml", "yml", "xml", "log",
    "ini", "conf", "rs", "py", "js", "ts", "c", "h", "cpp", "java", "go", "sh", "qml", "tex",
    "srt",
];

pub fn is_supported(path: &Path) -> bool {
    let ext = extension(path);
    TEXT_EXTENSIONS.contains(&ext.as_str())
        || ["pdf", "docx", "odt", "html", "htm", "epub"].contains(&ext.as_str())
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// Removes XML/HTML tags, turning block boundaries into newlines and decoding
/// the common entities. Script and style contents are dropped.
pub fn strip_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len() / 2);
    let mut rest = s;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        let Some(end) = after.find('>') else { break };
        let tag = after[1..end].trim_start_matches('/').to_ascii_lowercase();
        let name: String = tag
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == ':')
            .collect();
        rest = &after[end + 1..];
        if (name == "script" || name == "style") && !after[1..].starts_with('/') {
            let close = format!("</{name}");
            match rest.to_ascii_lowercase().find(&close) {
                Some(i) => rest = &rest[i..],
                None => rest = "",
            }
            continue;
        }
        if matches!(
            name.as_str(),
            "p" | "br"
                | "div"
                | "li"
                | "tr"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "w:p"
                | "text:p"
                | "text:h"
                | "title"
                | "section"
        ) {
            out.push('\n');
        }
    }
    out.push_str(rest);
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    collapse_blank_lines(&decoded)
}

fn collapse_blank_lines(s: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in s.lines().map(str::trim_end) {
        if line.trim().is_empty() {
            blank += 1;
            if blank > 1 {
                continue;
            }
        } else {
            blank = 0;
        }
        out.push_str(line.trim_start_matches([' ', '\t']).trim_end());
        out.push('\n');
    }
    out.trim().to_string()
}

fn zip_entry(path: &Path, names: &[&str]) -> Result<Vec<String>> {
    let f = std::fs::File::open(path)?;
    let mut z = zip::ZipArchive::new(f).context("not a valid ZIP-based document")?;
    let mut out = Vec::new();
    let all: Vec<String> = z.file_names().map(String::from).collect();
    for want in names {
        for n in all.iter().filter(|n| match want.strip_suffix('*') {
            Some(prefix) => n.starts_with(prefix),
            None => n == want,
        }) {
            let mut s = String::new();
            z.by_name(n)?
                .take(16 * 1024 * 1024)
                .read_to_string(&mut s)?;
            out.push(s);
        }
    }
    Ok(out)
}

/// Extracts plain text from a supported document.
pub fn extract_text(path: &Path) -> Result<String> {
    let ext = extension(path);
    match ext.as_str() {
        "pdf" => {
            let out = Command::new("pdftotext")
                .args(["-layout", "-q", "-enc", "UTF-8"])
                .arg(path)
                .arg("-")
                .output()
                .context("pdftotext (poppler-utils) is required to read PDFs")?;
            if !out.status.success() {
                bail!(
                    "could not read PDF: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            Ok(collapse_blank_lines(&String::from_utf8_lossy(&out.stdout)))
        }
        "docx" => Ok(strip_markup(
            &zip_entry(path, &["word/document.xml"])?.join("\n"),
        )),
        "odt" => Ok(strip_markup(&zip_entry(path, &["content.xml"])?.join("\n"))),
        "epub" => {
            let parts = zip_entry(path, &["OEBPS/*", "OPS/*", "EPUB/*", "text/*"])?;
            Ok(strip_markup(
                &parts
                    .into_iter()
                    .filter(|p| p.contains("<html"))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ))
        }
        "html" | "htm" => Ok(strip_markup(&read_limited(path)?)),
        e if TEXT_EXTENSIONS.contains(&e) => read_limited(path),
        _ => bail!("unsupported file type '.{ext}'"),
    }
}

fn read_limited(path: &Path) -> Result<String> {
    let mut s = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_TEXT_BYTES)
        .read_to_end(&mut s)?;
    if s.contains(&0) {
        bail!("file looks binary");
    }
    Ok(String::from_utf8_lossy(&s).into_owned())
}

/// Splits text into chunks of about `size` characters on paragraph or
/// sentence boundaries, with `overlap` characters carried over.
pub fn chunk(text: &str, size: usize, overlap: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut cur = String::new();
    let pieces = text.split("\n\n").flat_map(|p| {
        if p.chars().count() > size {
            p.split_inclusive(['.', '!', '?'])
                .map(str::to_string)
                .collect::<Vec<_>>()
        } else {
            vec![p.to_string()]
        }
    });
    for piece in pieces {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        if !cur.is_empty() && cur.chars().count() + piece.chars().count() > size {
            chunks.push(cur.clone());
            let tail: String = cur
                .chars()
                .rev()
                .take(overlap)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            cur = tail;
        }
        if !cur.is_empty() {
            cur.push_str("\n\n");
        }
        // A single giant "sentence" is hard-split.
        let mut p = piece.to_string();
        while p.chars().count() > size * 2 {
            let head: String = p.chars().take(size).collect();
            p = p.chars().skip(size).collect();
            cur.push_str(&head);
            chunks.push(std::mem::take(&mut cur));
        }
        cur.push_str(&p);
    }
    if !cur.trim().is_empty() {
        chunks.push(cur);
    }
    chunks
}

/// Truncates to at most `max` characters, marking the cut.
pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        format!(
            "{}\n[… truncated, {} characters total]",
            s.chars().take(max).collect::<String>(),
            s.chars().count()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn strips_html() {
        let h = "<html><head><style>p{}</style><script>alert(1)</script></head><body><h1>Título</h1><p>Olá &amp; adeus</p></body></html>";
        assert_eq!(strip_markup(h), "Título\n\nOlá & adeus");
    }

    #[test]
    fn chunks_respect_size() {
        let text = (0..50)
            .map(|i| format!("Parágrafo número {i} com algum texto."))
            .collect::<Vec<_>>()
            .join("\n\n");
        let c = chunk(&text, 200, 30);
        assert!(c.len() > 5);
        assert!(
            c.iter().all(|x| x.chars().count() <= 260),
            "{:?}",
            c.iter().map(|x| x.len()).collect::<Vec<_>>()
        );
        assert!(c[0].contains("número 0"));
        assert!(c.last().unwrap().contains("número 49"));
        let giant = "x".repeat(1000);
        assert!(chunk(&giant, 100, 0).len() >= 5);
    }

    #[test]
    fn extracts_docx_and_text() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.docx");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        z.write_all(b"<w:document><w:body><w:p><w:r><w:t>Primeiro</w:t></w:r></w:p><w:p><w:t>Segundo</w:t></w:p></w:body></w:document>").unwrap();
        z.finish().unwrap();
        assert_eq!(extract_text(&p).unwrap(), "Primeiro\n\nSegundo");

        let t = d.path().join("n.md");
        std::fs::write(&t, "# Nota").unwrap();
        assert_eq!(extract_text(&t).unwrap(), "# Nota");
        let b = d.path().join("b.txt");
        std::fs::write(&b, [0u8, 1, 2]).unwrap();
        assert!(extract_text(&b).is_err());
        assert!(extract_text(&d.path().join("x.exe")).is_err());
    }

    #[test]
    fn truncation() {
        assert_eq!(truncate("abc", 5), "abc");
        assert!(truncate("abcdef", 3).starts_with("abc\n[…"));
    }
}
