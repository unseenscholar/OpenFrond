mod zip_bundle;

use crate::config::PaperSize;
use crate::latex::ast::{BlockNode, DrawColor, LatexDocument};
use crate::latex::bibtex::{parse_bibtex, BibEntry};
use crate::latex::parser::parse_latex;
use crate::latex::serializer::serialize_latex;
use crate::pdf_writer::write_pdf_bytes;
use crate::project::templates::DocumentTemplate;
use crate::typesetter::validator::{validate_latex, Diagnostic};
use crate::typesetter::{typeset_document_with_options, LayoutElement, TypesetPage};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

const WEBUI_HTML: &str = include_str!("webui.html");
const PWA_MANIFEST: &str = r##"{
  "name": "OpenFrond Studio",
  "short_name": "OpenFrond",
  "start_url": "/",
  "display": "standalone",
  "background_color": "#0b1120",
  "theme_color": "#4f46e5"
}"##;

#[allow(dead_code)]
pub struct WebServerHandle {
    pub url: String,
    stop_flag: Arc<AtomicBool>,
    join_handle: Option<JoinHandle<()>>,
}

#[allow(dead_code)]
impl WebServerHandle {
    pub fn start(
        bind_addr: &str,
        project_dir: Option<PathBuf>,
        auth_token: Option<String>,
    ) -> io::Result<Self> {
        let listener = TcpListener::bind(bind_addr)?;
        let actual_addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);
        let root = Arc::new(project_dir);
        let tok = Arc::new(auth_token);

        let handle = thread::Builder::new()
            .name("openfrond-webui".to_string())
            .spawn(move || {
                serve_loop(listener, root, tok, stop_clone);
            })?;

        Ok(Self {
            url: format!("http://{}", actual_addr),
            stop_flag,
            join_handle: Some(handle),
        })
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for WebServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn run_blocking_server(
    bind_addr: &str,
    project_dir: Option<PathBuf>,
    auth_token: Option<String>,
    open_browser: bool,
) -> io::Result<()> {
    let listener = TcpListener::bind(bind_addr)?;
    let actual_addr = listener.local_addr()?;
    let url = if let Some(ref tok) = auth_token {
        format!("http://{}/?token={}", actual_addr, tok)
    } else {
        format!("http://{}", actual_addr)
    };
    println!("OpenFrond Studio 2.5 WebUI listening on {}", url);
    if let Some(ref dir) = project_dir {
        println!("Serving project directory: {}", dir.display());
    }
    if open_browser {
        try_open_url(&url);
    }
    let stop_flag = Arc::new(AtomicBool::new(false));
    serve_loop(listener, Arc::new(project_dir), Arc::new(auth_token), stop_flag);
    Ok(())
}

fn try_open_url(url: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = std::process::Command::new("termux-open-url").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "android")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
}

fn serve_loop(
    listener: TcpListener,
    project_dir: Arc<Option<PathBuf>>,
    auth_token: Arc<Option<String>>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _peer)) => {
                let root = Arc::clone(&project_dir);
                let tok = Arc::clone(&auth_token);
                let _ = thread::spawn(move || {
                    let _ = handle_connection(stream, root.as_deref(), tok.as_deref());
                });
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(40));
            }
            Err(_) => {
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

#[derive(Deserialize)]
struct RenderRequest {
    source: String,
    #[serde(default)]
    paper: Option<String>,
    #[serde(default)]
    font_pt: Option<f32>,
    #[serde(default)]
    margin_pt: Option<f32>,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    doc_theme: Option<String>,
}

#[derive(Serialize)]
struct OutlineItem {
    level: u8,
    title: String,
    line: usize,
}

#[derive(Serialize)]
struct InlineNote {
    line: usize,
    text: String,
}

#[derive(Serialize)]
struct DocStats {
    words: usize,
    chars: usize,
    equations: usize,
    figures: usize,
    tables: usize,
    citations: usize,
}

#[derive(Serialize)]
struct RenderResponse {
    document: LatexDocument,
    pages: Vec<TypesetPage>,
    diagnostics: Vec<Diagnostic>,
    labels: Vec<String>,
    outline: Vec<OutlineItem>,
    inline_notes: Vec<InlineNote>,
    bib_entries: Vec<BibEntry>,
    stats: DocStats,
}

#[derive(Serialize)]
struct SerializeResponse {
    source: String,
}

#[derive(Serialize)]
struct TemplateInfo {
    name: &'static str,
    category: &'static str,
    source: &'static str,
}

#[derive(Deserialize)]
struct SaveFileRequest {
    name: String,
    source: String,
}

#[derive(Deserialize)]
struct FileOpRequest {
    op: String,
    name: String,
    #[serde(default)]
    new_name: Option<String>,
}

#[derive(Deserialize)]
struct UploadImageRequest {
    name: String,
    base64: String,
}

#[derive(Deserialize)]
struct AddBibRequest {
    entry_type: String,
    key: String,
    title: String,
    author: String,
    year: String,
}

fn handle_connection(
    mut stream: TcpStream,
    project_dir: Option<&Path>,
    auth_token: Option<&str>,
) -> io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut reader = BufReader::new(stream.try_clone()?);

    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return write_response(&mut stream, "400 Bad Request", "text/plain", b"Bad Request");
    }
    let method = parts[0];
    let raw_target = parts[1];
    let (path, query) = raw_target.split_once('?').unwrap_or((raw_target, ""));

    let mut content_length = 0usize;
    let mut bearer_header: Option<String> = None;
    loop {
        let mut header_line = String::new();
        if reader.read_line(&mut header_line)? == 0 {
            break;
        }
        let trimmed = header_line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_length = v.trim().parse().unwrap_or(0);
            } else if k.trim().eq_ignore_ascii_case("x-openfrond-token") {
                bearer_header = Some(v.trim().to_string());
            }
        }
    }

    if let Some(required) = auth_token {
        let ok_query = query_param(query, "token").as_deref() == Some(required);
        let ok_hdr = bearer_header.as_deref() == Some(required);
        if path != "/manifest.json" && !ok_query && !ok_hdr {
            return write_response(
                &mut stream,
                "401 Unauthorized",
                "text/plain",
                b"Unauthorized: missing or invalid token",
            );
        }
    }

    let mut body = vec![0u8; content_length.min(16 * 1024 * 1024)];
    if !body.is_empty() {
        reader.read_exact(&mut body)?;
    }

    match (method, path) {
        ("GET", "/") | ("GET", "/index.html") => write_response(
            &mut stream,
            "200 OK",
            "text/html; charset=utf-8",
            WEBUI_HTML.as_bytes(),
        ),
        ("GET", "/manifest.json") => write_response(
            &mut stream,
            "200 OK",
            "application/manifest+json",
            PWA_MANIFEST.as_bytes(),
        ),
        ("GET", "/api/templates") => {
            let list: Vec<TemplateInfo> = DocumentTemplate::ALL
                .iter()
                .map(|t| TemplateInfo {
                    name: t.label(),
                    category: t.category(),
                    source: t.source(),
                })
                .collect();
            write_json(&mut stream, &list)
        }
        ("POST", "/api/render") => {
            let Ok(req) = serde_json::from_slice::<RenderRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            let resp = render_source(&req, project_dir);
            write_json(&mut stream, &resp)
        }
        ("POST", "/api/serialize") => {
            let Ok(doc) = serde_json::from_slice::<LatexDocument>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid AST");
            };
            let source = serialize_latex(&doc);
            write_json(&mut stream, &SerializeResponse { source })
        }
        ("POST", "/api/export-pdf") => {
            let Ok(req) = serde_json::from_slice::<RenderRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            let pages = render_pages_from_req(&req, project_dir);
            let pdf = write_pdf_bytes(&pages);
            write_attachment(&mut stream, "application/pdf", "openfrond-document.pdf", &pdf)
        }
        ("POST", "/api/export-zip") => {
            let Ok(req) = serde_json::from_slice::<RenderRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            let zip = build_overleaf_zip(&req.source, project_dir);
            write_attachment(
                &mut stream,
                "application/zip",
                "openfrond-overleaf-bundle.zip",
                &zip,
            )
        }
        ("GET", "/api/files") => write_json(&mut stream, &list_project_files(project_dir)),
        ("GET", "/api/file") => {
            let Some(root) = project_dir else {
                return write_response(&mut stream, "404 Not Found", "text/plain", b"No project");
            };
            let Some(rel) = query_param(query, "name") else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Missing name");
            };
            let Some(safe_path) = resolve_safe_path(root, &rel) else {
                return write_response(&mut stream, "403 Forbidden", "text/plain", b"Invalid path");
            };
            match fs::read_to_string(&safe_path) {
                Ok(content) => write_json(&mut stream, &SerializeResponse { source: content }),
                Err(_) => write_response(&mut stream, "404 Not Found", "text/plain", b"Not found"),
            }
        }
        ("POST", "/api/file") => {
            let Some(root) = project_dir else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"No project");
            };
            let Ok(req) = serde_json::from_slice::<SaveFileRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            let Some(safe_path) = resolve_safe_path(root, &req.name) else {
                return write_response(&mut stream, "403 Forbidden", "text/plain", b"Invalid path");
            };
            match fs::write(&safe_path, &req.source) {
                Ok(_) => write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}"),
                Err(e) => write_response(
                    &mut stream,
                    "500 Internal Server Error",
                    "text/plain",
                    e.to_string().as_bytes(),
                ),
            }
        }
        ("POST", "/api/file-op") => {
            let Some(root) = project_dir else {
                return write_json(&mut stream, &list_project_files(project_dir));
            };
            let Ok(req) = serde_json::from_slice::<FileOpRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            if let Some(p) = resolve_safe_path(root, &req.name) {
                match req.op.as_str() {
                    "create" => {
                        if !p.exists() {
                            let _ = fs::write(&p, DocumentTemplate::Article.source());
                        }
                    }
                    "delete" => {
                        let _ = fs::remove_file(&p);
                    }
                    "duplicate" => {
                        let dest_name = req
                            .new_name
                            .unwrap_or_else(|| format!("copy-{}", req.name));
                        if let Some(dp) = resolve_safe_path(root, &dest_name) {
                            let _ = fs::copy(&p, &dp);
                        }
                    }
                    "rename" => {
                        if let Some(nn) = req.new_name {
                            if let Some(dp) = resolve_safe_path(root, &nn) {
                                let _ = fs::rename(&p, &dp);
                            }
                        }
                    }
                    _ => {}
                }
            }
            write_json(&mut stream, &list_project_files(project_dir))
        }
        ("POST", "/api/upload-image") => {
            let Ok(req) = serde_json::from_slice::<UploadImageRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            let clean_name: String = req
                .name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
                .collect();
            let final_name = if clean_name.is_empty() {
                "image.png".to_string()
            } else {
                clean_name
            };
            if let Some(root) = project_dir {
                if let (Some(dest), Some(raw_bytes)) =
                    (resolve_safe_path(root, &final_name), decode_base64(&req.base64))
                {
                    let _ = fs::write(dest, raw_bytes);
                }
            }
            write_json(&mut stream, &SerializeResponse { source: final_name })
        }
        ("GET", "/api/bib") => write_json(&mut stream, &load_project_bibs(project_dir)),
        ("POST", "/api/bib") => {
            let Ok(req) = serde_json::from_slice::<AddBibRequest>(&body) else {
                return write_response(&mut stream, "400 Bad Request", "text/plain", b"Invalid JSON");
            };
            if let Some(root) = project_dir {
                let bib_path = root.join("references.bib");
                let mut existing = fs::read_to_string(&bib_path).unwrap_or_default();
                if !existing.is_empty() && !existing.ends_with('\n') {
                    existing.push('\n');
                }
                existing.push_str(&format!(
                    "\n@{}{{{},\n  author = {{{}}},\n  title  = {{{}}},\n  year   = {{{}}}\n}}\n",
                    req.entry_type.trim(),
                    req.key.trim(),
                    req.author.trim(),
                    req.title.trim(),
                    req.year.trim()
                ));
                let _ = fs::write(&bib_path, existing);
            }
            write_json(&mut stream, &load_project_bibs(project_dir))
        }
        ("GET", "/api/recovery") => {
            let text = project_dir
                .and_then(|r| fs::read_to_string(r.join(".openfrond.recovery")).ok())
                .unwrap_or_default();
            write_json(&mut stream, &SerializeResponse { source: text })
        }
        ("POST", "/api/recovery") => {
            if let Some(root) = project_dir {
                let _ = fs::write(root.join(".openfrond.recovery"), &body);
            }
            write_response(&mut stream, "200 OK", "application/json", b"{\"ok\":true}")
        }
        ("GET", "/api/snapshots") => {
            read_sidecar_json(&mut stream, project_dir, ".openfrond-snapshots.json")
        }
        ("POST", "/api/snapshots") => {
            write_sidecar_json(&mut stream, project_dir, ".openfrond-snapshots.json", &body)
        }
        ("GET", "/api/comments") => {
            read_sidecar_json(&mut stream, project_dir, ".openfrond-comments.json")
        }
        ("POST", "/api/comments") => {
            write_sidecar_json(&mut stream, project_dir, ".openfrond-comments.json", &body)
        }
        _ => write_response(&mut stream, "404 Not Found", "text/plain", b"Not Found"),
    }
}

fn build_overleaf_zip(source: &str, project_dir: Option<&Path>) -> Vec<u8> {
    let mut owned: Vec<(String, Vec<u8>)> = Vec::new();
    owned.push(("main.tex".to_string(), source.as_bytes().to_vec()));

    if let Some(root) = project_dir {
        if let Ok(rd) = fs::read_dir(root) {
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_file() {
                    continue;
                }
                let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if name.starts_with('.') || name == "main.tex" {
                    continue;
                }
                let ext = p
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(ext.as_str(), "bib" | "png" | "jpg" | "jpeg" | "tex") {
                    if let Ok(bytes) = fs::read(&p) {
                        owned.push((name.to_string(), bytes));
                    }
                }
            }
        }
    }

    let refs: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(n, b)| (n.as_str(), b.as_slice()))
        .collect();
    zip_bundle::build_zip_bytes(&refs)
}

fn render_pages_from_req(req: &RenderRequest, project_dir: Option<&Path>) -> Vec<TypesetPage> {
    let paper = parse_paper(req.paper.as_deref());
    let font_pt = req.font_pt.unwrap_or(11.0).clamp(8.0, 18.0);
    let margin_pt = req.margin_pt.unwrap_or(64.0).clamp(24.0, 110.0);
    let document = parse_latex(&req.source);
    let bibs = load_project_bibs(project_dir);
    let mut pages = typeset_document_with_options(&document, &bibs, paper, font_pt, margin_pt);

    if req.draft.unwrap_or(false) {
        for p in &mut pages {
            let mut line_count = 0usize;
            p.elements.retain(|el| match el {
                LayoutElement::Line { .. } => {
                    line_count += 1;
                    line_count <= 45
                }
                _ => true,
            });
        }
    }

    if let Some(theme) = req.doc_theme.as_deref() {
        let heading_color = match theme {
            "academic-blue" => Some(DrawColor::Custom(29, 78, 216)),
            "warm-editorial" => Some(DrawColor::Custom(146, 64, 14)),
            "corporate-slate" => Some(DrawColor::Custom(30, 58, 95)),
            _ => None,
        };
        if let Some(hc) = heading_color {
            for p in &mut pages {
                for el in &mut p.elements {
                    if let LayoutElement::Text(ref mut run) = el {
                        if run.size_pt >= font_pt + 1.5 && run.color == DrawColor::Black {
                            run.color = hc;
                        }
                    }
                }
            }
        }
    }
    pages
}

fn read_sidecar_json(
    stream: &mut TcpStream,
    project_dir: Option<&Path>,
    filename: &str,
) -> io::Result<()> {
    if let Some(root) = project_dir {
        if let Ok(bytes) = fs::read(root.join(filename)) {
            return write_response(stream, "200 OK", "application/json", &bytes);
        }
    }
    write_response(stream, "200 OK", "application/json", b"[]")
}

fn write_sidecar_json(
    stream: &mut TcpStream,
    project_dir: Option<&Path>,
    filename: &str,
    body: &[u8],
) -> io::Result<()> {
    if let Some(root) = project_dir {
        let _ = fs::write(root.join(filename), body);
    }
    write_response(stream, "200 OK", "application/json", b"{\"ok\":true}")
}

fn render_source(req: &RenderRequest, project_dir: Option<&Path>) -> RenderResponse {
    let document = parse_latex(&req.source);
    let bibs = load_project_bibs(project_dir);
    let diagnostics = validate_latex(&req.source, &bibs);
    let pages = render_pages_from_req(req, project_dir);
    let (outline, labels, inline_notes, citations) = extract_source_index(&req.source);

    let mut equations = 0usize;
    let mut figures = 0usize;
    let mut tables = 0usize;
    for b in &document.blocks {
        match b {
            BlockNode::DisplayMath { .. } => equations += 1,
            BlockNode::Figure { .. } | BlockNode::Drawing { .. } | BlockNode::Chart { .. } => {
                figures += 1
            }
            BlockNode::Table { .. } => tables += 1,
            _ => {}
        }
    }
    let words = req.source.split_whitespace().count();
    let chars = req.source.chars().count();

    RenderResponse {
        document,
        pages,
        diagnostics,
        labels,
        outline,
        inline_notes,
        bib_entries: bibs,
        stats: DocStats {
            words,
            chars,
            equations,
            figures,
            tables,
            citations,
        },
    }
}

fn extract_source_index(source: &str) -> (Vec<OutlineItem>, Vec<String>, Vec<InlineNote>, usize) {
    let mut outline = Vec::new();
    let mut labels = Vec::new();
    let mut inline_notes = Vec::new();
    let mut citations = 0usize;

    for (idx, raw) in source.lines().enumerate() {
        let line_no = idx + 1;
        let t = raw.trim();
        if let Some(note_pos) = t.find("% NOTE:") {
            inline_notes.push(InlineNote {
                line: line_no,
                text: t[note_pos + 7..].trim().to_string(),
            });
        }
        if t.starts_with('%') {
            continue;
        }
        let heading_specs = [
            ("\\subsubsection*{", 3u8),
            ("\\subsubsection{", 3u8),
            ("\\subsection*{", 2u8),
            ("\\subsection{", 2u8),
            ("\\section*{", 1u8),
            ("\\section{", 1u8),
        ];
        for (prefix, lvl) in heading_specs {
            if let Some(after) = t.strip_prefix(prefix) {
                if let Some(end) = after.find('}') {
                    outline.push(OutlineItem {
                        level: lvl,
                        title: after[..end].trim().to_string(),
                        line: line_no,
                    });
                }
                break;
            }
        }
        let mut scan = t;
        while let Some(pos) = scan.find("\\label{") {
            let after = &scan[pos + 7..];
            if let Some(end) = after.find('}') {
                let lbl = after[..end].trim().to_string();
                if !lbl.is_empty() && !labels.contains(&lbl) {
                    labels.push(lbl);
                }
                scan = &after[end + 1..];
            } else {
                break;
            }
        }
        let mut cscan = t;
        while let Some(pos) = cscan.find("\\cite{") {
            citations += 1;
            cscan = &cscan[pos + 6..];
        }
    }

    (outline, labels, inline_notes, citations)
}

fn parse_paper(s: Option<&str>) -> PaperSize {
    match s.unwrap_or("A4").to_ascii_lowercase().as_str() {
        "letter" | "us letter" => PaperSize::Letter,
        "slides16x9" | "16:9" | "slides" => PaperSize::Slides16x9,
        _ => PaperSize::A4,
    }
}

fn load_project_bibs(project_dir: Option<&Path>) -> Vec<BibEntry> {
    let mut entries = Vec::new();
    let Some(root) = project_dir else {
        return entries;
    };
    if let Ok(rd) = fs::read_dir(root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|s| s.to_str()) == Some("bib") {
                if let Ok(raw) = fs::read_to_string(&p) {
                    entries.extend(parse_bibtex(&raw));
                }
            }
        }
    }
    entries
}

fn list_project_files(project_dir: Option<&Path>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(root) = project_dir else {
        return out;
    };
    if let Ok(rd) = fs::read_dir(root) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() {
                if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
                    if ext.eq_ignore_ascii_case("tex") || ext.eq_ignore_ascii_case("bib") {
                        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                            out.push(name.to_string());
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out
}

fn resolve_safe_path(root: &Path, rel: &str) -> Option<PathBuf> {
    if rel.contains("..") || rel.starts_with('/') || rel.starts_with('\\') {
        return None;
    }
    let candidate = root.join(rel);
    if candidate.starts_with(root) {
        Some(candidate)
    } else {
        None
    }
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v.replace("%20", " "));
            }
        }
    }
    None
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return None,
        };
        buf = (buf << 6) | (val as u32);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Some(out)
}

fn write_json<T: Serialize>(stream: &mut TcpStream, value: &T) -> io::Result<()> {
    let json = serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec());
    write_response(stream, "200 OK", "application/json", &json)
}

fn write_attachment(
    stream: &mut TcpStream,
    content_type: &str,
    filename: &str,
    data: &[u8],
) -> io::Result<()> {
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Disposition: attachment; filename=\"{}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        content_type,
        filename,
        data.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(data)?;
    stream.flush()
}

fn write_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> io::Result<()> {
    let header = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        content_type,
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}
