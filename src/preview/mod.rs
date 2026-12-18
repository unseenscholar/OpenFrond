use crate::config::PaperSize;
use crate::typesetter::{FontStyle, LayoutElement, TypesetPage};
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Stroke, Ui, Vec2};

pub struct VectorPreview {
    pub zoom: f32,
}

impl VectorPreview {
    pub fn new() -> Self {
        Self { zoom: 1.0 }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        pages: &[TypesetPage],
        paper_size: &mut PaperSize,
    ) -> bool {
        let mut export_clicked = false;

        ui.horizontal(|ui| {
            ui.label(format!("Pages: {}", pages.len()));
            ui.separator();
            if ui.small_button("−").clicked() {
                self.zoom = (self.zoom - 0.15).max(0.45);
            }
            ui.label(format!("{}%", (self.zoom * 100.0).round() as u32));
            if ui.small_button("+").clicked() {
                self.zoom = (self.zoom + 0.15).min(2.5);
            }
            if ui.small_button("Fit").clicked() {
                self.zoom = 1.0;
            }
            ui.separator();
            egui::ComboBox::from_id_salt("paper_size_combo")
                .selected_text(paper_size.label())
                .width(80.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(paper_size, PaperSize::A4, PaperSize::A4.label());
                    ui.selectable_value(paper_size, PaperSize::Letter, PaperSize::Letter.label());
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Export PDF").clicked() {
                    export_clicked = true;
                }
            });
        });

        ui.separator();

        egui::ScrollArea::both()
            .id_salt("vector_preview_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = (ui.available_width() - 32.0).max(260.0);

                for page in pages {
                    let scale = (avail_w / page.width_pt) * self.zoom;
                    let page_size = Vec2::new(page.width_pt * scale, page.height_pt * scale);

                    ui.vertical_centered(|ui| {
                        let (rect, _resp) = ui.allocate_exact_size(page_size, egui::Sense::hover());
                        let painter = ui.painter_at(rect);

                        let shadow_rect = rect.translate(Vec2::new(3.0, 3.0));
                        painter.rect_filled(
                            shadow_rect,
                            Rounding::same(2.0),
                            Color32::from_black_alpha(35),
                        );
                        painter.rect_filled(rect, Rounding::same(2.0), Color32::WHITE);
                        painter.rect_stroke(
                            rect,
                            Rounding::same(2.0),
                            Stroke::new(1.0, Color32::from_gray(205)),
                        );

                        for elem in &page.elements {
                            match elem {
                                LayoutElement::Text(run) => {
                                    let pos = Pos2::new(
                                        rect.left() + run.x_pt * scale,
                                        rect.top() + run.y_pt * scale,
                                    );
                                    let family = match run.style {
                                        FontStyle::Monospace => FontFamily::Monospace,
                                        _ => FontFamily::Proportional,
                                    };
                                    painter.text(
                                        pos,
                                        Align2::LEFT_TOP,
                                        &run.text,
                                        FontId::new((run.size_pt * scale).max(6.0), family),
                                        run.color.egui_color(),
                                    );
                                }
                                LayoutElement::Line {
                                    x1,
                                    y1,
                                    x2,
                                    y2,
                                    thickness,
                                    arrow,
                                    color,
                                } => {
                                    let p1 = Pos2::new(
                                        rect.left() + x1 * scale,
                                        rect.top() + y1 * scale,
                                    );
                                    let p2 = Pos2::new(
                                        rect.left() + x2 * scale,
                                        rect.top() + y2 * scale,
                                    );
                                    let c = color.egui_color();
                                    painter.line_segment(
                                        [p1, p2],
                                        Stroke::new((*thickness * scale).max(0.75), c),
                                    );
                                    if *arrow {
                                        let d = p2 - p1;
                                        let len = d.length();
                                        if len > 2.0 {
                                            let u = d / len;
                                            let perp = Vec2::new(-u.y, u.x);
                                            let hl = (7.5 * scale).max(4.0);
                                            let hw = (3.5 * scale).max(2.0);
                                            painter.add(egui::Shape::convex_polygon(
                                                vec![
                                                    p2,
                                                    p2 - u * hl + perp * hw,
                                                    p2 - u * hl - perp * hw,
                                                ],
                                                c,
                                                Stroke::NONE,
                                            ));
                                        }
                                    }
                                }
                                LayoutElement::Polyline {
                                    points,
                                    thickness,
                                    color,
                                } => {
                                    if points.len() >= 2 {
                                        let pts: Vec<Pos2> = points
                                            .iter()
                                            .map(|&(x, y)| {
                                                Pos2::new(
                                                    rect.left() + x * scale,
                                                    rect.top() + y * scale,
                                                )
                                            })
                                            .collect();
                                        painter.add(egui::Shape::line(
                                            pts,
                                            Stroke::new(
                                                (*thickness * scale).max(0.8),
                                                color.egui_color(),
                                            ),
                                        ));
                                    }
                                }
                                LayoutElement::Rect {
                                    x,
                                    y,
                                    w,
                                    h,
                                    stroke,
                                    fill,
                                    color,
                                } => {
                                    let r = Rect::from_min_size(
                                        Pos2::new(rect.left() + x * scale, rect.top() + y * scale),
                                        Vec2::new(w * scale, h * scale),
                                    );
                                    let c = color.egui_color();
                                    if *fill {
                                        painter.rect_filled(r, Rounding::ZERO, c);
                                    }
                                    painter.rect_stroke(
                                        r,
                                        Rounding::ZERO,
                                        Stroke::new((*stroke * scale).max(0.6), c),
                                    );
                                }
                                LayoutElement::Circle {
                                    cx,
                                    cy,
                                    r,
                                    stroke,
                                    fill,
                                    color,
                                } => {
                                    let center = Pos2::new(
                                        rect.left() + cx * scale,
                                        rect.top() + cy * scale,
                                    );
                                    let c = color.egui_color();
                                    if *fill {
                                        painter.circle_filled(center, r * scale, c);
                                    }
                                    painter.circle_stroke(
                                        center,
                                        r * scale,
                                        Stroke::new((*stroke * scale).max(0.6), c),
                                    );
                                }
                                LayoutElement::Polygon {
                                    points,
                                    stroke,
                                    fill,
                                    color,
                                } => {
                                    if points.len() >= 3 {
                                        let pts: Vec<Pos2> = points
                                            .iter()
                                            .map(|&(x, y)| {
                                                Pos2::new(
                                                    rect.left() + x * scale,
                                                    rect.top() + y * scale,
                                                )
                                            })
                                            .collect();
                                        let c = color.egui_color();
                                        if *fill {
                                            painter.add(egui::Shape::convex_polygon(
                                                pts.clone(),
                                                c,
                                                Stroke::NONE,
                                            ));
                                        }
                                        if *stroke > 0.0 {
                                            painter.add(egui::Shape::closed_line(
                                                pts,
                                                Stroke::new((*stroke * scale).max(0.6), c),
                                            ));
                                        }
                                    }
                                }
                            }
                        }

                        ui.add_space(14.0);
                    });
                }
            });

        export_clicked
    }
}
