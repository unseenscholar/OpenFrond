use egui::{Context, RichText, TextEdit, Window};
use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserMode {
    OpenFolder,
    OpenTex,
    SaveTex,
    ExportPdf,
}

pub enum BrowserOutcome {
    None,
    Cancelled,
    Selected(BrowserMode, PathBuf),
}

pub struct FileBrowserModal {
    pub open: bool,
    pub mode: BrowserMode,
    current_dir: PathBuf,
    filename_input: String,
    entries: Vec<(String, PathBuf, bool)>,
    error: Option<String>,
}

impl FileBrowserModal {
    pub fn new() -> Self {
        let start = env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        Self {
            open: false,
            mode: BrowserMode::OpenTex,
            current_dir: start,
            filename_input: String::new(),
            entries: Vec::new(),
            error: None,
        }
    }

    pub fn open_for(&mut self, mode: BrowserMode, initial_dir: Option<PathBuf>, default_name: &str) {
        self.mode = mode;
        self.open = true;
        self.error = None;
        if let Some(dir) = initial_dir {
            if dir.is_dir() {
                self.current_dir = dir;
            }
        }
        self.filename_input = default_name.to_string();
        self.reload_entries();
    }

    fn reload_entries(&mut self) {
        self.entries.clear();
        self.error = None;
        match fs::read_dir(&self.current_dir) {
            Ok(rd) => {
                for entry in rd.flatten() {
                    let path = entry.path();
                    let is_dir = path.is_dir();
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    if !is_dir {
                        let ext = path
                            .extension()
                            .and_then(|s| s.to_str())
                            .unwrap_or("")
                            .to_ascii_lowercase();
                        let allowed = match self.mode {
                            BrowserMode::OpenFolder => false,
                            BrowserMode::OpenTex | BrowserMode::SaveTex => ext == "tex",
                            BrowserMode::ExportPdf => ext == "pdf",
                        };
                        if !allowed {
                            continue;
                        }
                    }
                    self.entries.push((name, path, is_dir));
                }
                self.entries.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
            }
            Err(e) => {
                self.error = Some(format!("Cannot read directory: {}", e));
            }
        }
    }

    pub fn show(&mut self, ctx: &Context) -> BrowserOutcome {
        if !self.open {
            return BrowserOutcome::None;
        }

        let title = match self.mode {
            BrowserMode::OpenFolder => "Open Project Folder",
            BrowserMode::OpenTex => "Open LaTeX (.tex) File",
            BrowserMode::SaveTex => "Save LaTeX (.tex) File",
            BrowserMode::ExportPdf => "Export PDF Document",
        };

        let mut outcome = BrowserOutcome::None;
        let mut keep_open = self.open;

        Window::new(title)
            .open(&mut keep_open)
            .collapsible(false)
            .default_size([560.0, 420.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("⬆ Up").clicked() {
                        if let Some(parent) = self.current_dir.parent() {
                            self.current_dir = parent.to_path_buf();
                            self.reload_entries();
                        }
                    }
                    ui.label(RichText::new(self.current_dir.to_string_lossy()).monospace());
                });

                if let Some(ref err) = self.error {
                    ui.colored_label(ui.visuals().error_fg_color, err);
                }

                ui.separator();

                let mut navigate_to: Option<PathBuf> = None;
                let mut picked_file: Option<PathBuf> = None;

                egui::ScrollArea::vertical().max_height(270.0).show(ui, |ui| {
                    for (name, path, is_dir) in &self.entries {
                        let label = if *is_dir {
                            format!("📁 {}/", name)
                        } else {
                            format!("📄 {}", name)
                        };
                        if ui.selectable_label(false, label).clicked() {
                            if *is_dir {
                                navigate_to = Some(path.clone());
                            } else if self.mode == BrowserMode::OpenTex {
                                picked_file = Some(path.clone());
                            } else {
                                self.filename_input = name.clone();
                            }
                        }
                    }
                });

                if let Some(dir) = navigate_to {
                    self.current_dir = dir;
                    self.reload_entries();
                }

                if let Some(file) = picked_file {
                    outcome = BrowserOutcome::Selected(self.mode, file);
                    self.open = false;
                    return;
                }

                ui.separator();

                match self.mode {
                    BrowserMode::OpenFolder => {
                        ui.horizontal(|ui| {
                            if ui.button("Select This Folder").clicked() {
                                outcome = BrowserOutcome::Selected(
                                    self.mode,
                                    self.current_dir.clone(),
                                );
                                self.open = false;
                            }
                            if ui.button("Cancel").clicked() {
                                outcome = BrowserOutcome::Cancelled;
                                self.open = false;
                            }
                        });
                    }
                    BrowserMode::SaveTex | BrowserMode::ExportPdf => {
                        ui.horizontal(|ui| {
                            ui.label("Filename:");
                            ui.add(TextEdit::singleline(&mut self.filename_input).desired_width(260.0));
                            let action_label = if self.mode == BrowserMode::ExportPdf {
                                "Export"
                            } else {
                                "Save"
                            };
                            if ui.button(action_label).clicked()
                                && !self.filename_input.trim().is_empty()
                            {
                                let mut fname = self.filename_input.trim().to_string();
                                let ext = if self.mode == BrowserMode::ExportPdf {
                                    ".pdf"
                                } else {
                                    ".tex"
                                };
                                if !fname.ends_with(ext) {
                                    fname.push_str(ext);
                                }
                                outcome = BrowserOutcome::Selected(
                                    self.mode,
                                    self.current_dir.join(fname),
                                );
                                self.open = false;
                            }
                            if ui.button("Cancel").clicked() {
                                outcome = BrowserOutcome::Cancelled;
                                self.open = false;
                            }
                        });
                    }
                    BrowserMode::OpenTex => {
                        if ui.button("Cancel").clicked() {
                            outcome = BrowserOutcome::Cancelled;
                            self.open = false;
                        }
                    }
                }
            });

        if !keep_open {
            self.open = false;
        }
        outcome
    }
}
