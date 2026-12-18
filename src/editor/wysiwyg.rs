use crate::editor::chart_editor::show_chart_editor;
use crate::editor::figure_canvas::show_figure_canvas;
use crate::latex::ast::{
    BlockNode, ChartKind, ChartSeries, DrawColor, DrawShape, HeadingLevel, LatexDocument,
};
use crate::latex::bibtex::BibEntry;
use egui::{Color32, FontId, Frame, RichText, Rounding, Stroke, TextEdit, Ui};

pub fn show_wysiwyg_editor(
    ui: &mut Ui,
    doc: &mut LatexDocument,
    bib_entries: &[BibEntry],
    selected_block: &mut Option<usize>,
) -> bool {
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        if ui.button("+ Section").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::Heading {
                    level: HeadingLevel::Section,
                    numbered: true,
                    text: "New Section".to_string(),
                    label: String::new(),
                },
            );
            changed = true;
        }
        if ui.button("+ Subsection").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::Heading {
                    level: HeadingLevel::Subsection,
                    numbered: true,
                    text: "New Subsection".to_string(),
                    label: String::new(),
                },
            );
            changed = true;
        }
        if ui.button("+ Paragraph").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::Paragraph {
                    text: String::new(),
                },
            );
            changed = true;
        }
        if ui.button("+ Equation").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::DisplayMath {
                    latex: "a^2 + b^2 = c^2".to_string(),
                    numbered: true,
                    label: String::new(),
                },
            );
            changed = true;
        }
        if ui.button("+ List").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::List {
                    ordered: false,
                    items: vec!["First item".to_string()],
                },
            );
            changed = true;
        }
        if ui.button("+ Draw Figure").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::Drawing {
                    caption: "Vector Diagram".to_string(),
                    label: "fig:diagram".to_string(),
                    canvas_w: 10.0,
                    canvas_h: 4.5,
                    shapes: vec![
                        DrawShape::Rect {
                            x1: 1.0,
                            y1: 1.5,
                            x2: 3.5,
                            y2: 3.0,
                            color: DrawColor::Blue,
                            label: "Input".to_string(),
                        },
                        DrawShape::Line {
                            x1: 3.5,
                            y1: 2.25,
                            x2: 6.25,
                            y2: 2.25,
                            arrow: true,
                            color: DrawColor::Black,
                        },
                        DrawShape::Circle {
                            cx: 7.5,
                            cy: 2.25,
                            r: 0.9,
                            color: DrawColor::Green,
                            label: "Output".to_string(),
                        },
                    ],
                    raw_tikz: None,
                },
            );
            changed = true;
        }
        if ui.button("+ Chart / Plot").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::Chart {
                    title: "Experimental Results".to_string(),
                    caption: "Measured performance across runs.".to_string(),
                    label: "fig:chart".to_string(),
                    kind: ChartKind::Line,
                    x_label: "Trial".to_string(),
                    y_label: "Score".to_string(),
                    show_grid: true,
                    series: vec![ChartSeries {
                        name: "Model A".to_string(),
                        color: DrawColor::Blue,
                        points: vec![(1.0, 2.0), (2.0, 4.5), (3.0, 6.2), (4.0, 8.1)],
                    }],
                },
            );
            changed = true;
        }
        if ui.button("+ Table").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::Table {
                    caption: "Summary Table".to_string(),
                    label: "tab:summary".to_string(),
                    headers: vec!["Metric".into(), "Value".into()],
                    rows: vec![vec!["Latency".into(), "< 1 ms".into()]],
                },
            );
            changed = true;
        }
        if ui.button("+ TOC").clicked() {
            insert_block(
                doc,
                selected_block,
                BlockNode::RawLatex {
                    code: "\\tableofcontents".to_string(),
                },
            );
            changed = true;
        }

        ui.separator();

        let can_inline = selected_block
            .and_then(|idx| doc.blocks.get(idx))
            .is_some_and(|b| matches!(b, BlockNode::Paragraph { .. }));

        ui.add_enabled_ui(can_inline, |ui| {
            if ui.button(RichText::new("B").strong()).clicked() {
                append_inline(doc, *selected_block, " \\textbf{bold}");
                changed = true;
            }
            if ui.button(RichText::new("I").italics()).clicked() {
                append_inline(doc, *selected_block, " \\textit{italic}");
                changed = true;
            }
            if ui.button(RichText::new("<>").monospace()).clicked() {
                append_inline(doc, *selected_block, " \\texttt{code}");
                changed = true;
            }
            if ui.button("$x$").clicked() {
                append_inline(doc, *selected_block, " $x^2$");
                changed = true;
            }
            if !bib_entries.is_empty() {
                ui.menu_button("Cite", |ui| {
                    for entry in bib_entries {
                        let lbl = format!(
                            "{} — {}",
                            entry.key,
                            entry.title.as_deref().unwrap_or("(untitled)")
                        );
                        if ui.button(lbl).clicked() {
                            append_inline(doc, *selected_block, &format!(" \\cite{{{}}}", entry.key));
                            changed = true;
                            ui.close_menu();
                        }
                    }
                });
            }
        });
    });

    ui.separator();

    egui::ScrollArea::vertical()
        .id_salt("wysiwyg_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let paper_fill = if ui.visuals().dark_mode {
                Color32::from_rgb(30, 32, 38)
            } else {
                Color32::from_rgb(252, 252, 250)
            };

            Frame::none()
                .fill(paper_fill)
                .rounding(Rounding::same(6.0))
                .stroke(Stroke::new(
                    1.0,
                    ui.visuals().widgets.noninteractive.bg_stroke.color,
                ))
                .inner_margin(egui::Margin::symmetric(24.0, 20.0))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().min(840.0));

                    let title = doc.metadata.title.get_or_insert_with(String::new);
                    if ui
                        .add(
                            TextEdit::singleline(title)
                                .hint_text("Document Title")
                                .font(FontId::proportional(24.0))
                                .frame(false)
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        doc.metadata.has_maketitle = true;
                        changed = true;
                    }

                    ui.horizontal(|ui| {
                        let author = doc.metadata.author.get_or_insert_with(String::new);
                        ui.label(RichText::new("Author:").weak());
                        if ui
                            .add(
                                TextEdit::singleline(author)
                                    .hint_text("Author Name")
                                    .desired_width(220.0),
                            )
                            .changed()
                        {
                            changed = true;
                        }

                        let date = doc.metadata.date.get_or_insert_with(|| "\\today".to_string());
                        ui.label(RichText::new("Date:").weak());
                        if ui.add(TextEdit::singleline(date).desired_width(120.0)).changed() {
                            changed = true;
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);

                    let mut action: Option<BlockAction> = None;
                    let block_count = doc.blocks.len();

                    for idx in 0..block_count {
                        let is_selected = *selected_block == Some(idx);
                        let stroke = if is_selected {
                            Stroke::new(1.5, ui.visuals().selection.stroke.color)
                        } else {
                            Stroke::new(0.5, Color32::TRANSPARENT)
                        };

                        let resp = Frame::none()
                            .rounding(Rounding::same(4.0))
                            .stroke(stroke)
                            .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(block_badge(&doc.blocks[idx])).small().weak(),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui.small_button("✕").clicked() {
                                                action = Some(BlockAction::Delete(idx));
                                            }
                                            if idx + 1 < block_count
                                                && ui.small_button("↓").clicked()
                                            {
                                                action = Some(BlockAction::MoveDown(idx));
                                            }
                                            if idx > 0 && ui.small_button("↑").clicked() {
                                                action = Some(BlockAction::MoveUp(idx));
                                            }
                                        },
                                    );
                                });

                                if edit_block_ui(ui, &mut doc.blocks[idx], idx) {
                                    *selected_block = Some(idx);
                                    changed = true;
                                }
                            });

                        if resp.response.clicked() {
                            *selected_block = Some(idx);
                        }
                        ui.add_space(4.0);
                    }

                    if let Some(act) = action {
                        match act {
                            BlockAction::Delete(i) => {
                                doc.blocks.remove(i);
                                *selected_block = None;
                                changed = true;
                            }
                            BlockAction::MoveUp(i) if i > 0 => {
                                doc.blocks.swap(i, i - 1);
                                *selected_block = Some(i - 1);
                                changed = true;
                            }
                            BlockAction::MoveDown(i) if i + 1 < doc.blocks.len() => {
                                doc.blocks.swap(i, i + 1);
                                *selected_block = Some(i + 1);
                                changed = true;
                            }
                            _ => {}
                        }
                    }
                });
        });

    changed
}

enum BlockAction {
    Delete(usize),
    MoveUp(usize),
    MoveDown(usize),
}

fn insert_block(doc: &mut LatexDocument, selected: &mut Option<usize>, block: BlockNode) {
    let insert_at = selected
        .map(|i| (i + 1).min(doc.blocks.len()))
        .unwrap_or(doc.blocks.len());
    doc.blocks.insert(insert_at, block);
    *selected = Some(insert_at);
}

fn append_inline(doc: &mut LatexDocument, selected: Option<usize>, snippet: &str) {
    if let Some(idx) = selected {
        if let Some(BlockNode::Paragraph { text }) = doc.blocks.get_mut(idx) {
            text.push_str(snippet);
        }
    }
}

fn block_badge(block: &BlockNode) -> &'static str {
    match block {
        BlockNode::Heading { level, .. } => level.label(),
        BlockNode::Paragraph { .. } => "Paragraph",
        BlockNode::DisplayMath { numbered: true, .. } => "Equation (numbered)",
        BlockNode::DisplayMath { numbered: false, .. } => "Display Math",
        BlockNode::List { ordered: false, .. } => "Bullet List",
        BlockNode::List { ordered: true, .. } => "Numbered List",
        BlockNode::Figure { .. } => "Image Figure",
        BlockNode::Drawing { .. } => "Vector Figure (TikZ)",
        BlockNode::Chart { .. } => "Scientific Chart (pgfplots)",
        BlockNode::Table { .. } => "Table",
        BlockNode::RawLatex { .. } => "Raw LaTeX",
    }
}

fn edit_block_ui(ui: &mut Ui, block: &mut BlockNode, idx: usize) -> bool {
    let mut changed = false;

    match block {
        BlockNode::Heading {
            level,
            numbered,
            text,
            label,
        } => {
            let size = match level {
                HeadingLevel::Section => 20.0,
                HeadingLevel::Subsection => 17.0,
                HeadingLevel::Subsubsection => 15.0,
            };
            ui.horizontal(|ui| {
                if ui.checkbox(numbered, "#").on_hover_text("Numbered").changed() {
                    changed = true;
                }
                if ui
                    .add(
                        TextEdit::singleline(text)
                            .font(FontId::proportional(size))
                            .desired_width(ui.available_width() - 130.0),
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .add(TextEdit::singleline(label).hint_text("sec:label").desired_width(110.0))
                    .changed()
                {
                    changed = true;
                }
            });
        }
        BlockNode::Paragraph { text } => {
            if ui
                .add(
                    TextEdit::multiline(text)
                        .id_salt(("para", idx))
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
        }
        BlockNode::DisplayMath {
            latex,
            numbered,
            label,
        } => {
            ui.horizontal(|ui| {
                if ui.checkbox(numbered, "Numbered").changed() {
                    changed = true;
                }
                if ui
                    .add(TextEdit::singleline(label).hint_text("eq:label").desired_width(140.0))
                    .changed()
                {
                    changed = true;
                }
            });
            if ui
                .add(
                    TextEdit::multiline(latex)
                        .id_salt(("math", idx))
                        .code_editor()
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
        }
        BlockNode::List { ordered, items } => {
            ui.horizontal(|ui| {
                if ui.checkbox(ordered, "Ordered (enumerate)").changed() {
                    changed = true;
                }
                if ui.small_button("+ Item").clicked() {
                    items.push(String::new());
                    changed = true;
                }
            });
            let mut remove_item = None;
            for (item_i, item) in items.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    let bullet = if *ordered {
                        format!("{}.", item_i + 1)
                    } else {
                        "•".to_string()
                    };
                    ui.label(bullet);
                    if ui
                        .add(TextEdit::singleline(item).desired_width(ui.available_width() - 32.0))
                        .changed()
                    {
                        changed = true;
                    }
                    if ui.small_button("✕").clicked() {
                        remove_item = Some(item_i);
                    }
                });
            }
            if let Some(ri) = remove_item {
                if items.len() > 1 {
                    items.remove(ri);
                    changed = true;
                }
            }
        }
        BlockNode::Drawing {
            caption,
            label,
            canvas_w,
            canvas_h,
            shapes,
            raw_tikz,
        } => {
            if let Some(ref mut raw) = raw_tikz {
                ui.label(RichText::new("Advanced TikZ Picture (native renderer)").small().color(Color32::from_gray(100)));
                if ui
                    .add(
                        TextEdit::multiline(raw)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    )
                    .changed()
                {
                    changed = true;
                }
            } else if show_figure_canvas(ui, idx, *canvas_w, *canvas_h, shapes, caption, label) {
                changed = true;
            }
        }
        BlockNode::Chart {
            title,
            caption,
            label,
            kind,
            x_label,
            y_label,
            show_grid,
            series,
        } => {
            if show_chart_editor(
                ui, idx, title, caption, label, kind, x_label, y_label, show_grid, series,
            ) {
                changed = true;
            }
        }
        BlockNode::Figure {
            path,
            caption,
            label,
            width,
        } => {
            egui::Grid::new(("fig_grid", idx))
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label("Image Path:");
                    if ui.add(TextEdit::singleline(path).desired_width(300.0)).changed() {
                        changed = true;
                    }
                    ui.end_row();
                    ui.label("Caption:");
                    if ui.add(TextEdit::singleline(caption).desired_width(300.0)).changed() {
                        changed = true;
                    }
                    ui.end_row();
                    ui.label("Label:");
                    if ui.add(TextEdit::singleline(label).desired_width(200.0)).changed() {
                        changed = true;
                    }
                    ui.end_row();
                    ui.label("Width:");
                    if ui.add(TextEdit::singleline(width).desired_width(200.0)).changed() {
                        changed = true;
                    }
                    ui.end_row();
                });
        }
        BlockNode::Table {
            caption,
            label,
            headers,
            rows,
        } => {
            ui.horizontal(|ui| {
                ui.label("Caption:");
                if ui.add(TextEdit::singleline(caption).desired_width(200.0)).changed() {
                    changed = true;
                }
                if ui
                    .add(TextEdit::singleline(label).hint_text("tab:label").desired_width(100.0))
                    .changed()
                {
                    changed = true;
                }
                if ui.small_button("+ Row").clicked() {
                    rows.push(vec![String::new(); headers.len()]);
                    changed = true;
                }
                if ui.small_button("+ Col").clicked() {
                    headers.push(format!("Col {}", headers.len() + 1));
                    for r in rows.iter_mut() {
                        r.push(String::new());
                    }
                    changed = true;
                }
            });
            egui::Grid::new(("tbl_grid", idx)).striped(true).show(ui, |ui| {
                for h in headers.iter_mut() {
                    if ui.add(TextEdit::singleline(h).desired_width(120.0)).changed() {
                        changed = true;
                    }
                }
                ui.end_row();
                for r in rows.iter_mut() {
                    for cell in r.iter_mut() {
                        if ui.add(TextEdit::singleline(cell).desired_width(120.0)).changed() {
                            changed = true;
                        }
                    }
                    ui.end_row();
                }
            });
        }
        BlockNode::RawLatex { code } => {
            if ui
                .add(
                    TextEdit::multiline(code)
                        .id_salt(("raw", idx))
                        .code_editor()
                        .desired_rows(2)
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                changed = true;
            }
        }
    }

    changed
}
