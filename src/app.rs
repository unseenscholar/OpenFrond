use crate::config::{AppConfig, EditorMode};
use crate::editor::history::History;
use crate::editor::source::show_source_editor;
use crate::editor::wysiwyg::show_wysiwyg_editor;
use crate::latex::ast::{BlockNode, LatexDocument};
use crate::latex::parser::parse_latex;
use crate::latex::serializer::serialize_latex;
use crate::pdf_writer::write_pdf_bytes;
use crate::preview::VectorPreview;
use crate::project::templates::DocumentTemplate;
use crate::project::ProjectWorkspace;
use crate::typesetter::validator::{validate_latex, Diagnostic, DiagnosticLevel};
use crate::typesetter::{typeset_document_with_options, TypesetPage};
use crate::ui::file_browser::{BrowserMode, BrowserOutcome, FileBrowserModal};
use crate::web::WebServerHandle;
use egui::{Key, Modifiers, RichText, TextEdit};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

pub struct OpenFrondApp {
    config: AppConfig,
    mode: EditorMode,
    document: LatexDocument,
    source_text: String,
    history: History<String>,
    selected_block: Option<usize>,
    workspace: ProjectWorkspace,
    pages: Vec<TypesetPage>,
    preview: VectorPreview,
    diagnostics: Vec<Diagnostic>,
    status_message: String,
    dirty: bool,
    show_diagnostics: bool,
    show_find: bool,
    find_query: String,
    replace_query: String,
    browser: FileBrowserModal,
    web_server: Option<WebServerHandle>,
}

impl OpenFrondApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let config = AppConfig::load();
        apply_theme(&cc.egui_ctx, config.dark_mode);

        let initial_source = DocumentTemplate::Article.source().to_string();
        let document = parse_latex(&initial_source);

        let mut workspace = ProjectWorkspace::new();
        if let Some(ref last_dir) = config.last_project_dir {
            if last_dir.exists() {
                workspace.open_folder(last_dir.clone());
            }
        }

        let mut app = Self {
            config,
            mode: EditorMode::Wysiwyg,
            document,
            source_text: initial_source,
            history: History::new(150),
            selected_block: Some(0),
            workspace,
            pages: Vec::new(),
            preview: VectorPreview::new(),
            diagnostics: Vec::new(),
            status_message: "Ready (OpenFrond Studio 2.0 Pure-Rust Engine)".to_string(),
            dirty: false,
            show_diagnostics: false,
            show_find: false,
            find_query: String::new(),
            replace_query: String::new(),
            browser: FileBrowserModal::new(),
            web_server: None,
        };
        app.retypeset();
        app
    }

    fn retypeset(&mut self) {
        let start = Instant::now();
        self.diagnostics = validate_latex(&self.source_text, &self.workspace.bib_entries);
        self.pages = typeset_document_with_options(
            &self.document,
            &self.workspace.bib_entries,
            self.config.paper_size,
            self.config.base_font_pt,
            self.config.margin_pt,
        );
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        let words = self.source_text.split_whitespace().count();
        self.status_message = format!(
            "{} page(s) · {} words · Typeset in {:.2} ms",
            self.pages.len(),
            words,
            ms
        );
    }

    fn open_tex_file(&mut self, path: PathBuf) {
        if let Ok(content) = fs::read_to_string(&path) {
            self.history.push(self.source_text.clone());
            self.source_text = content;
            self.document = parse_latex(&self.source_text);
            self.workspace.active_file = Some(path);
            self.selected_block = None;
            self.dirty = false;
            self.retypeset();
        }
    }

    fn save_active_file(&mut self) {
        if let Some(ref path) = self.workspace.active_file {
            if fs::write(path, &self.source_text).is_ok() {
                self.dirty = false;
                self.status_message = format!("Saved {}", path.display());
                self.workspace.refresh_files();
            }
        } else {
            self.browser
                .open_for(BrowserMode::SaveTex, self.workspace.root_dir.clone(), "main.tex");
        }
    }

    fn export_pdf_dialog(&mut self) {
        let default_name = self
            .workspace
            .active_file
            .as_ref()
            .and_then(|p| p.file_stem())
            .and_then(|s| s.to_str())
            .map(|s| format!("{}.pdf", s))
            .unwrap_or_else(|| "document.pdf".to_string());
        self.browser.open_for(
            BrowserMode::ExportPdf,
            self.workspace.root_dir.clone(),
            &default_name,
        );
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.save_active_file();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::E)) {
            self.export_pdf_dialog();
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            self.show_find = !self.show_find;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            if let Some(prev) = self.history.undo(self.source_text.clone()) {
                self.source_text = prev;
                self.document = parse_latex(&self.source_text);
                self.dirty = true;
                self.retypeset();
            }
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Y)) {
            if let Some(next) = self.history.redo(self.source_text.clone()) {
                self.source_text = next;
                self.document = parse_latex(&self.source_text);
                self.dirty = true;
                self.retypeset();
            }
        }
    }
}

impl eframe::App for OpenFrondApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_shortcuts(ctx);
        self.workspace.maybe_refresh();

        if let BrowserOutcome::Selected(mode, path) = self.browser.show(ctx) {
            match mode {
                BrowserMode::OpenFolder => {
                    self.config.last_project_dir = Some(path.clone());
                    self.config.save();
                    self.workspace.open_folder(path);
                    self.retypeset();
                }
                BrowserMode::OpenTex => self.open_tex_file(path),
                BrowserMode::SaveTex => {
                    if fs::write(&path, &self.source_text).is_ok() {
                        self.workspace.active_file = Some(path.clone());
                        self.dirty = false;
                        self.status_message = format!("Saved {}", path.display());
                        self.workspace.refresh_files();
                    }
                }
                BrowserMode::ExportPdf => {
                    let pdf_bytes = write_pdf_bytes(&self.pages);
                    match fs::write(&path, pdf_bytes) {
                        Ok(_) => self.status_message = format!("Exported PDF to {}", path.display()),
                        Err(e) => self.status_message = format!("PDF export failed: {}", e),
                    }
                }
            }
        }

        // Top Bar
        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open Folder...").clicked() {
                        self.browser.open_for(
                            BrowserMode::OpenFolder,
                            self.workspace.root_dir.clone(),
                            "",
                        );
                        ui.close_menu();
                    }
                    if ui.button("Open .tex File...").clicked() {
                        self.browser.open_for(
                            BrowserMode::OpenTex,
                            self.workspace.root_dir.clone(),
                            "",
                        );
                        ui.close_menu();
                    }
                    if ui.button("Save (Ctrl+S)").clicked() {
                        self.save_active_file();
                        ui.close_menu();
                    }
                    if ui.button("Export PDF (Ctrl+E)...").clicked() {
                        self.export_pdf_dialog();
                        ui.close_menu();
                    }
                    ui.separator();
                    ui.menu_button("New from Template", |ui| {
                        for tpl in DocumentTemplate::ALL {
                            if ui.button(tpl.label()).clicked() {
                                self.history.push(self.source_text.clone());
                                self.source_text = tpl.source().to_string();
                                self.document = parse_latex(&self.source_text);
                                self.workspace.active_file = None;
                                self.selected_block = None;
                                self.dirty = true;
                                self.retypeset();
                                ui.close_menu();
                            }
                        }
                    });
                });

                ui.separator();

                if ui
                    .selectable_label(self.mode == EditorMode::Wysiwyg, "Visual (WYSIWYG)")
                    .clicked()
                    && self.mode != EditorMode::Wysiwyg
                {
                    self.document = parse_latex(&self.source_text);
                    self.mode = EditorMode::Wysiwyg;
                    self.retypeset();
                }
                if ui
                    .selectable_label(self.mode == EditorMode::Source, "Code (LaTeX)")
                    .clicked()
                    && self.mode != EditorMode::Source
                {
                    self.source_text = serialize_latex(&self.document);
                    self.mode = EditorMode::Source;
                }

                ui.separator();

                if ui
                    .add_enabled(self.history.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    if let Some(prev) = self.history.undo(self.source_text.clone()) {
                        self.source_text = prev;
                        self.document = parse_latex(&self.source_text);
                        self.dirty = true;
                        self.retypeset();
                    }
                }
                if ui
                    .add_enabled(self.history.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    if let Some(next) = self.history.redo(self.source_text.clone()) {
                        self.source_text = next;
                        self.document = parse_latex(&self.source_text);
                        self.dirty = true;
                        self.retypeset();
                    }
                }
                ui.toggle_value(&mut self.show_find, "Find");

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .selectable_label(
                            self.config.dark_mode,
                            if self.config.dark_mode { "☀ Light" } else { "🌙 Dark" },
                        )
                        .clicked()
                    {
                        self.config.dark_mode = !self.config.dark_mode;
                        apply_theme(ctx, self.config.dark_mode);
                        self.config.save();
                    }
                    ui.toggle_value(&mut self.config.show_preview, "PDF Preview");
                    ui.toggle_value(&mut self.config.show_file_tree, "Outline/Files");
                    let web_running = self.web_server.is_some();
                    let web_lbl = if web_running {
                        "🌐 Stop WebUI"
                    } else {
                        "🌐 Serve WebUI"
                    };
                    if ui.selectable_label(web_running, web_lbl).clicked() {
                        if let Some(mut srv) = self.web_server.take() {
                            srv.stop();
                            self.status_message = "Stopped WebUI server".to_string();
                        } else {
                            match WebServerHandle::start(
                                "127.0.0.1:8080",
                                self.workspace.root_dir.clone(),
                                None,
                            ) {
                                Ok(srv) => {
                                    self.status_message = format!("WebUI running at {}", srv.url);
                                    self.web_server = Some(srv);
                                }
                                Err(e) => {
                                    self.status_message = format!("WebUI failed: {}", e);
                                }
                            }
                        }
                    }
                });
            });

            if self.show_find {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Find:");
                    ui.add(TextEdit::singleline(&mut self.find_query).desired_width(160.0));
                    ui.label("Replace:");
                    ui.add(TextEdit::singleline(&mut self.replace_query).desired_width(160.0));
                    if ui.button("Replace All").clicked() && !self.find_query.is_empty() {
                        self.history.push(self.source_text.clone());
                        self.source_text =
                            self.source_text.replace(&self.find_query, &self.replace_query);
                        self.document = parse_latex(&self.source_text);
                        self.dirty = true;
                        self.retypeset();
                    }
                });
            }
        });

        // Bottom Status Bar
        egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let err_count = self
                    .diagnostics
                    .iter()
                    .filter(|d| d.level == DiagnosticLevel::Error)
                    .count();
                let warn_count = self
                    .diagnostics
                    .iter()
                    .filter(|d| d.level == DiagnosticLevel::Warning)
                    .count();

                ui.label(&self.status_message);
                ui.separator();

                let diag_label = format!("{} Errors, {} Warnings", err_count, warn_count);
                if ui.selectable_label(self.show_diagnostics, diag_label).clicked() {
                    self.show_diagnostics = !self.show_diagnostics;
                }

                if self.dirty {
                    ui.separator();
                    ui.label(RichText::new("● Unsaved changes").weak());
                }
            });

            if self.show_diagnostics {
                ui.separator();
                egui::ScrollArea::vertical().max_height(130.0).show(ui, |ui| {
                    if self.diagnostics.is_empty() {
                        ui.label("No syntax or reference issues detected.");
                    } else {
                        for d in &self.diagnostics {
                            let color = match d.level {
                                DiagnosticLevel::Error => ui.visuals().error_fg_color,
                                DiagnosticLevel::Warning => ui.visuals().warn_fg_color,
                            };
                            let line_tag = d
                                .line
                                .map(|l| format!("Line {}: ", l))
                                .unwrap_or_default();
                            ui.colored_label(color, format!("{}{}", line_tag, d.message));
                        }
                    }
                });
            }
        });

        // Left Sidebar: Document Outline + Project Files
        if self.config.show_file_tree {
            egui::SidePanel::left("file_tree")
                .resizable(true)
                .default_width(230.0)
                .show(ctx, |ui| {
                    ui.heading("Outline");
                    egui::ScrollArea::vertical()
                        .id_salt("outline_scroll")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for (idx, block) in self.document.blocks.iter().enumerate() {
                                if let BlockNode::Heading { text, .. } = block {
                                    let sel = self.selected_block == Some(idx);
                                    if ui.selectable_label(sel, text).clicked() {
                                        self.selected_block = Some(idx);
                                    }
                                }
                            }
                        });

                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.heading("Files");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("↻").clicked() {
                                self.workspace.refresh_files();
                            }
                        });
                    });

                    if self.workspace.root_dir.is_none() {
                        ui.label(RichText::new("No folder open.").weak());
                        if ui.button("Open Project Folder").clicked() {
                            self.browser.open_for(BrowserMode::OpenFolder, None, "");
                        }
                    } else {
                        let mut to_open = None;
                        egui::ScrollArea::vertical().id_salt("files_scroll").show(ui, |ui| {
                            for f in &self.workspace.files {
                                let selected = self.workspace.active_file.as_ref() == Some(&f.path);
                                if ui.selectable_label(selected, &f.display_name).clicked() && f.is_tex {
                                    to_open = Some(f.path.clone());
                                }
                            }
                        });
                        if let Some(p) = to_open {
                            self.open_tex_file(p);
                        }
                    }
                });
        }

        // Right Live Vector PDF Preview Pane
        if self.config.show_preview {
            egui::SidePanel::right("pdf_preview")
                .resizable(true)
                .default_width(530.0)
                .min_width(300.0)
                .show(ctx, |ui| {
                    let prev_paper = self.config.paper_size;
                    let export = self.preview.show(ui, &self.pages, &mut self.config.paper_size);
                    if self.config.paper_size != prev_paper {
                        self.config.save();
                        self.retypeset();
                    }
                    if export {
                        self.export_pdf_dialog();
                    }
                });
        }

        // Center Editor Pane
        egui::CentralPanel::default().show(ctx, |ui| match self.mode {
            EditorMode::Wysiwyg => {
                let prev_source = self.source_text.clone();
                if show_wysiwyg_editor(
                    ui,
                    &mut self.document,
                    &self.workspace.bib_entries,
                    &mut self.selected_block,
                ) {
                    self.history.push(prev_source);
                    self.source_text = serialize_latex(&self.document);
                    self.dirty = true;
                    self.retypeset();
                }
            }
            EditorMode::Source => {
                let prev_source = self.source_text.clone();
                if show_source_editor(ui, &mut self.source_text) {
                    self.history.push(prev_source);
                    self.document = parse_latex(&self.source_text);
                    self.dirty = true;
                    self.retypeset();
                }
            }
        });
    }
}

fn apply_theme(ctx: &egui::Context, dark: bool) {
    if dark {
        ctx.set_visuals(egui::Visuals::dark());
    } else {
        ctx.set_visuals(egui::Visuals::light());
    }
}
