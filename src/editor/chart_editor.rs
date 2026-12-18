use crate::latex::ast::{ChartKind, ChartSeries, DrawColor};
use egui::{TextEdit, Ui};

/// Interactive scientific Chart / Plot block editor (Line, Bar, Scatter) with CSV paste support.
#[allow(clippy::too_many_arguments)]
pub fn show_chart_editor(
    ui: &mut Ui,
    idx: usize,
    title: &mut String,
    caption: &mut String,
    label: &mut String,
    kind: &mut ChartKind,
    x_label: &mut String,
    y_label: &mut String,
    show_grid: &mut bool,
    series: &mut Vec<ChartSeries>,
) -> bool {
    let mut changed = false;

    ui.horizontal_wrapped(|ui| {
        for k in ChartKind::ALL {
            if ui.selectable_value(kind, k, k.label()).changed() {
                changed = true;
            }
        }
        ui.separator();
        if ui.checkbox(show_grid, "Grid").changed() {
            changed = true;
        }
        if ui.small_button("+ Series").clicked() {
            let color = DrawColor::ALL[(series.len() + 1) % DrawColor::ALL.len()];
            series.push(ChartSeries {
                name: format!("Series {}", series.len() + 1),
                color,
                points: vec![(1.0, 2.0), (2.0, 4.0), (3.0, 3.5)],
            });
            changed = true;
        }
    });

    egui::Grid::new(("chart_meta", idx))
        .num_columns(4)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("Title:");
            if ui.add(TextEdit::singleline(title).desired_width(180.0)).changed() {
                changed = true;
            }
            ui.label("Label:");
            if ui.add(TextEdit::singleline(label).desired_width(120.0)).changed() {
                changed = true;
            }
            ui.end_row();

            ui.label("X Axis:");
            if ui.add(TextEdit::singleline(x_label).desired_width(180.0)).changed() {
                changed = true;
            }
            ui.label("Y Axis:");
            if ui.add(TextEdit::singleline(y_label).desired_width(120.0)).changed() {
                changed = true;
            }
            ui.end_row();
        });

    let mut remove_series = None;
    for (s_idx, s) in series.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Series:");
                if ui.add(TextEdit::singleline(&mut s.name).desired_width(130.0)).changed() {
                    changed = true;
                }
                for c in DrawColor::ALL {
                    let btn = egui::Button::new(" ").fill(c.egui_color());
                    if ui.add(btn).on_hover_text(c.tikz_name()).clicked() {
                        s.color = c;
                        changed = true;
                    }
                }
                if ui.small_button("+ Point").clicked() {
                    let next_x = s.points.last().map(|p| p.0 + 1.0).unwrap_or(1.0);
                    s.points.push((next_x, 1.0));
                    changed = true;
                }
                if ui.small_button("✕").on_hover_text("Delete series").clicked() {
                    remove_series = Some(s_idx);
                }
            });

            // Compact inline (x, y) data editor
            let mut remove_pt = None;
            ui.horizontal_wrapped(|ui| {
                for (p_idx, (x, y)) in s.points.iter_mut().enumerate() {
                    ui.label("(");
                    if ui.add(egui::DragValue::new(x).speed(0.1).max_decimals(2)).changed() {
                        changed = true;
                    }
                    ui.label(",");
                    if ui.add(egui::DragValue::new(y).speed(0.1).max_decimals(2)).changed() {
                        changed = true;
                    }
                    ui.label(")");
                    if s.points.len() > 1 && ui.small_button("×").clicked() {
                        remove_pt = Some(p_idx);
                    }
                }
            });
            if let Some(rp) = remove_pt {
                s.points.remove(rp);
                changed = true;
            }
        });
    }

    if let Some(rs) = remove_series {
        if series.len() > 1 {
            series.remove(rs);
            changed = true;
        }
    }

    ui.horizontal(|ui| {
        ui.label("Caption:");
        if ui.add(TextEdit::singleline(caption).desired_width(340.0)).changed() {
            changed = true;
        }
    });

    changed
}
