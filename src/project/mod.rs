pub mod templates;

use crate::latex::bibtex::{parse_bibtex, BibEntry};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ProjectFile {
    pub path: PathBuf,
    pub display_name: String,
    pub is_tex: bool,
    pub is_bib: bool,
}

#[allow(dead_code)]
pub struct ProjectWorkspace {
    pub root_dir: Option<PathBuf>,
    pub active_file: Option<PathBuf>,
    pub files: Vec<ProjectFile>,
    pub bib_entries: Vec<BibEntry>,
    last_poll: Instant,
}

#[allow(dead_code)]
impl ProjectWorkspace {
    pub fn new() -> Self {
        Self {
            root_dir: None,
            active_file: None,
            files: Vec::new(),
            bib_entries: Vec::new(),
            last_poll: Instant::now(),
        }
    }

    pub fn open_folder(&mut self, dir: PathBuf) {
        self.root_dir = Some(dir);
        self.refresh_files();
    }

    pub fn refresh_files(&mut self) {
        self.files.clear();
        self.bib_entries.clear();

        let Some(ref root) = self.root_dir else {
            return;
        };

        collect_files(root, root, &mut self.files);
        self.files.sort_by(|a, b| a.display_name.cmp(&b.display_name));

        for f in &self.files {
            if f.is_bib {
                if let Ok(raw) = fs::read_to_string(&f.path) {
                    self.bib_entries.extend(parse_bibtex(&raw));
                }
            }
        }
    }

    pub fn maybe_refresh(&mut self) {
        if self.root_dir.is_some() && self.last_poll.elapsed() >= Duration::from_secs(3) {
            self.last_poll = Instant::now();
            self.refresh_files();
        }
    }
}

fn collect_files(root: &Path, current: &Path, out: &mut Vec<ProjectFile>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "target" || name == "build" {
            continue;
        }
        if path.is_dir() {
            collect_files(root, &path, out);
        } else {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(ext.as_str(), "tex" | "bib" | "cls" | "sty" | "pdf") {
                let display_name = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push(ProjectFile {
                    is_tex: ext == "tex",
                    is_bib: ext == "bib",
                    path,
                    display_name,
                });
            }
        }
    }
}
