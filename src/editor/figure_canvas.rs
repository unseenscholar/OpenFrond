use crate::latex::ast::{simplify_polyline, DrawColor, DrawShape};
use egui::{Align2, Color32, FontId, Pos2, Rect, Rounding, Sense, Stroke, TextEdit, Ui, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawTool {
    Select,
    Rect,
    Circle,
    Arrow,
    Line,
    Freehand,
    Label,
}

impl DrawTool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Select => "↖ Select",
            Self::Rect => "▭ Box",
            Self::Circle => "◯ Circle",
            Self::Arrow => "➜ Arrow",
            Self::Line => "╱ Line",
            Self::Freehand => "✎ Pen",
            Self::Label => "T Label",
        }
    }

    pub const ALL: [Self; 7] = [
        Self::Select,
        Self::Rect,
        Self::Circle,
        Self::Arrow,
        Self::Line,
        Self::Freehand,
        Self::Label,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragAction {
    MoveShape(usize),
    ResizeCorner(usize, u8), // 0=TL, 1=TR, 2=BR, 3=BL or Line endpoints (0=p1, 1=p2)
    DrawNew,
}

#[derive(Debug, Clone)]
pub struct CanvasState {
    pub tool: DrawTool,
    pub color: DrawColor,
    pub snap_grid: bool,
    pub label_text: String,
    pub selected_shape: Option<usize>,
    drag_action: Option<DragAction>,
    drag_start: Option<(f32, f32)>,
    last_drag_pos: Option<(f32, f32)>,
    freehand_buffer: Vec<(f32, f32)>,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            tool: DrawTool::Select,
            color: DrawColor::Blue,
            snap_grid: true,
            label_text: "Node".to_string(),
            selected_shape: None,
            drag_action: None,
            drag_start: None,
            last_drag_pos: None,
            freehand_buffer: Vec::new(),
        }
    }
}

/// Interactive vector figure canvas with Select/Move/Resize handles, Freehand pen with RDP smoothing,
/// Rect/Circle/Line/Arrow/Label tools, and live TikZ sync.
pub fn show_figure_canvas(
    ui: &mut Ui,
    block_idx: usize,
    canvas_w: f32,
    canvas_h: f32,
    shapes: &mut Vec<DrawShape>,
    caption: &mut String,
    label: &mut String,
) -> bool {
    let mut changed = false;

    let state_id = ui.make_persistent_id(("fig_canvas_pro_state", block_idx));
    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp_mut_or_default::<CanvasState>(state_id).clone());

    if state.selected_shape.is_some_and(|i| i >= shapes.len()) {
        state.selected_shape = None;
    }

    // Main drawing toolbar
    ui.horizontal_wrapped(|ui| {
        for tool in DrawTool::ALL {
            ui.selectable_value(&mut state.tool, tool, tool.label());
        }
        ui.separator();
        for c in DrawColor::ALL {
            let selected = state.color == c;
            let btn = egui::Button::new("  ")
                .fill(c.egui_color())
                .stroke(if selected {
                    Stroke::new(2.0, Color32::YELLOW)
                } else {
                    Stroke::new(1.0, Color32::DARK_GRAY)
                });
            if ui.add(btn).on_hover_text(c.tikz_name()).clicked() {
                state.color = c;
                if let Some(si) = state.selected_shape {
                    if let Some(sh) = shapes.get_mut(si) {
                        sh.set_color(c);
                        changed = true;
                    }
                }
            }
        }
        ui.separator();
        ui.checkbox(&mut state.snap_grid, "Snap");
        if ui.small_button("Undo Shape").clicked() && !shapes.is_empty() {
            shapes.pop();
            state.selected_shape = None;
            changed = true;
        }
        if ui.small_button("Clear").clicked() && !shapes.is_empty() {
            shapes.clear();
            state.selected_shape = None;
            changed = true;
        }
    });

    // Selected shape inspector bar
    if let Some(si) = state.selected_shape {
        if let Some(sh) = shapes.get_mut(si) {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Selected:").strong());
                match sh {
                    DrawShape::Rect { label: l, .. }
                    | DrawShape::Circle { label: l, .. }
                    | DrawShape::Label { text: l, .. } => {
                        ui.label("Text:");
                        if ui.add(TextEdit::singleline(l).desired_width(140.0)).changed() {
                            changed = true;
                        }
                    }
                    DrawShape::Line { arrow, .. } => {
                        if ui.checkbox(arrow, "Arrowhead").changed() {
                            changed = true;
                        }
                    }
                    DrawShape::Freehand { stroke_width, .. } => {
                        ui.label("Width:");
                        if ui
                            .add(egui::DragValue::new(stroke_width).speed(0.1).range(0.6..=5.0))
                            .changed()
                        {
                            changed = true;
                        }
                    }
                }
                if ui.small_button("Duplicate").clicked() {
                    let mut dup = sh.clone();
                    dup.translate(0.4, 0.4);
                    shapes.push(dup);
                    state.selected_shape = Some(shapes.len() - 1);
                    changed = true;
                }
                if ui.small_button("Delete").clicked() {
                    shapes.remove(si);
                    state.selected_shape = None;
                    changed = true;
                }
            });
        }
    } else if matches!(state.tool, DrawTool::Label | DrawTool::Rect | DrawTool::Circle) {
        ui.horizontal(|ui| {
            ui.label("New shape text:");
            ui.add(TextEdit::singleline(&mut state.label_text).desired_width(180.0));
        });
    }

    // Interactive drawing surface
    let avail_w = ui.available_width().min(720.0).max(260.0);
    let scale = avail_w / canvas_w;
    let desired = Vec2::new(avail_w, canvas_h * scale);

    let (rect, response) = ui.allocate_exact_size(desired, Sense::click_and_drag());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, Rounding::same(4.0), Color32::WHITE);
    painter.rect_stroke(rect, Rounding::same(4.0), Stroke::new(1.0, Color32::from_gray(190)));

    // Grid
    let grid_step = 0.5f32;
    let grid_color = Color32::from_gray(236);
    let mut gx = grid_step;
    while gx < canvas_w {
        let px = rect.left() + gx * scale;
        painter.line_segment(
            [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
            Stroke::new(0.5, grid_color),
        );
        gx += grid_step;
    }
    let mut gy = grid_step;
    while gy < canvas_h {
        let py = rect.top() + gy * scale;
        painter.line_segment(
            [Pos2::new(rect.left(), py), Pos2::new(rect.right(), py)],
            Stroke::new(0.5, grid_color),
        );
        gy += grid_step;
    }

    let to_canvas = |pos: Pos2, snap: bool| -> (f32, f32) {
        let mut x = ((pos.x - rect.left()) / scale).clamp(0.0, canvas_w);
        let mut y = ((pos.y - rect.top()) / scale).clamp(0.0, canvas_h);
        if snap {
            x = (x * 4.0).round() / 4.0;
            y = (y * 4.0).round() / 4.0;
        }
        (x, y)
    };
    let to_screen = |x: f32, y: f32| Pos2::new(rect.left() + x * scale, rect.top() + y * scale);

    // Paint all shapes
    for shape in shapes.iter() {
        paint_shape(&painter, rect, scale, shape);
    }

    // Paint selection box & resize handles
    if let Some(si) = state.selected_shape {
        if let Some(sh) = shapes.get(si) {
            paint_selection_handles(&painter, rect, scale, sh);
        }
    }

    // Pointer interaction
    match state.tool {
        DrawTool::Select => {
            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let (cx, cy) = to_canvas(pos, false);
                    state.selected_shape = hit_test_shapes(shapes, cx, cy);
                }
            }
            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let (cx, cy) = to_canvas(pos, false);
                    // Check handles of currently selected shape first
                    if let Some(si) = state.selected_shape {
                        if let Some(handle_idx) = hit_test_handles(&shapes[si], cx, cy, 0.28) {
                            state.drag_action = Some(DragAction::ResizeCorner(si, handle_idx));
                            state.last_drag_pos = Some((cx, cy));
                        }
                    }
                    if state.drag_action.is_none() {
                        if let Some(hit) = hit_test_shapes(shapes, cx, cy) {
                            state.selected_shape = Some(hit);
                            state.drag_action = Some(DragAction::MoveShape(hit));
                            state.last_drag_pos = Some(to_canvas(pos, state.snap_grid));
                        } else {
                            state.selected_shape = None;
                        }
                    }
                }
            }
            if let (Some(action), Some(pos)) = (state.drag_action, response.interact_pointer_pos()) {
                match action {
                    DragAction::MoveShape(si) => {
                        let cur = to_canvas(pos, state.snap_grid);
                        if let Some(prev) = state.last_drag_pos {
                            let dx = cur.0 - prev.0;
                            let dy = cur.1 - prev.1;
                            if (dx.abs() + dy.abs()) > 1e-4 {
                                if let Some(sh) = shapes.get_mut(si) {
                                    sh.translate(dx, dy);
                                    changed = true;
                                }
                                state.last_drag_pos = Some(cur);
                            }
                        }
                    }
                    DragAction::ResizeCorner(si, handle_idx) => {
                        let (nx, ny) = to_canvas(pos, state.snap_grid);
                        if let Some(sh) = shapes.get_mut(si) {
                            apply_handle_drag(sh, handle_idx, nx, ny);
                            changed = true;
                        }
                    }
                    DragAction::DrawNew => {}
                }
                if response.drag_stopped() {
                    state.drag_action = None;
                    state.last_drag_pos = None;
                }
            } else if response.drag_stopped() {
                state.drag_action = None;
                state.last_drag_pos = None;
            }
        }
        DrawTool::Freehand => {
            if response.drag_started() {
                state.freehand_buffer.clear();
                if let Some(pos) = response.interact_pointer_pos() {
                    state.freehand_buffer.push(to_canvas(pos, false));
                }
            }
            if response.dragged() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let pt = to_canvas(pos, false);
                    let push = state
                        .freehand_buffer
                        .last()
                        .map(|last| ((pt.0 - last.0).powi(2) + (pt.1 - last.1).powi(2)).sqrt() > 0.08)
                        .unwrap_or(true);
                    if push {
                        state.freehand_buffer.push(pt);
                    }
                }
                if state.freehand_buffer.len() >= 2 {
                    let screen_pts: Vec<Pos2> = state
                        .freehand_buffer
                        .iter()
                        .map(|&(x, y)| to_screen(x, y))
                        .collect();
                    painter.add(egui::Shape::line(
                        screen_pts,
                        Stroke::new(2.0, state.color.egui_color()),
                    ));
                }
            }
            if response.drag_stopped() {
                if state.freehand_buffer.len() >= 2 {
                    let simplified = simplify_polyline(&state.freehand_buffer, 0.06);
                    shapes.push(DrawShape::Freehand {
                        points: simplified,
                        color: state.color,
                        stroke_width: 1.6,
                    });
                    state.selected_shape = Some(shapes.len() - 1);
                    changed = true;
                }
                state.freehand_buffer.clear();
            }
        }
        DrawTool::Label => {
            if response.clicked() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let (x, y) = to_canvas(pos, state.snap_grid);
                    let txt = if state.label_text.trim().is_empty() {
                        "Label".to_string()
                    } else {
                        state.label_text.trim().to_string()
                    };
                    shapes.push(DrawShape::Label {
                        x,
                        y,
                        text: txt,
                        color: state.color,
                    });
                    state.selected_shape = Some(shapes.len() - 1);
                    changed = true;
                }
            }
        }
        _ => {
            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    state.drag_start = Some(to_canvas(pos, state.snap_grid));
                    state.drag_action = Some(DragAction::DrawNew);
                }
            }
            if let (Some((sx, sy)), Some(pos)) = (state.drag_start, response.interact_pointer_pos()) {
                let (ex, ey) = to_canvas(pos, state.snap_grid);
                if let Some(preview_shape) = make_drag_shape(
                    state.tool,
                    sx,
                    sy,
                    ex,
                    ey,
                    state.color,
                    &state.label_text,
                ) {
                    paint_shape(&painter, rect, scale, &preview_shape);
                }
                if response.drag_stopped() {
                    if let Some(final_shape) = make_drag_shape(
                        state.tool,
                        sx,
                        sy,
                        ex,
                        ey,
                        state.color,
                        &state.label_text,
                    ) {
                        shapes.push(final_shape);
                        state.selected_shape = Some(shapes.len() - 1);
                        changed = true;
                    }
                    state.drag_start = None;
                    state.drag_action = None;
                }
            } else if response.drag_stopped() {
                state.drag_start = None;
                state.drag_action = None;
            }
        }
    }

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label("Caption:");
        if ui.add(TextEdit::singleline(caption).desired_width(280.0)).changed() {
            changed = true;
        }
        ui.label("Label:");
        if ui.add(TextEdit::singleline(label).desired_width(140.0)).changed() {
            changed = true;
        }
    });

    ui.ctx().data_mut(|d| {
        d.insert_temp(state_id, state);
    });

    changed
}

fn shape_handles(shape: &DrawShape) -> Vec<(f32, f32)> {
    match shape {
        DrawShape::Rect { x1, y1, x2, y2, .. } => vec![(*x1, *y1), (*x2, *y1), (*x2, *y2), (*x1, *y2)],
        DrawShape::Circle { cx, cy, r, .. } => vec![(cx + r, *cy)],
        DrawShape::Line { x1, y1, x2, y2, .. } => vec![(*x1, *y1), (*x2, *y2)],
        _ => Vec::new(),
    }
}

fn hit_test_handles(shape: &DrawShape, x: f32, y: f32, tol: f32) -> Option<u8> {
    for (idx, (hx, hy)) in shape_handles(shape).into_iter().enumerate() {
        if ((x - hx).powi(2) + (y - hy).powi(2)).sqrt() <= tol {
            return Some(idx as u8);
        }
    }
    None
}

fn apply_handle_drag(shape: &mut DrawShape, handle_idx: u8, nx: f32, ny: f32) {
    match shape {
        DrawShape::Rect { x1, y1, x2, y2, .. } => match handle_idx {
            0 => { *x1 = nx; *y1 = ny; }
            1 => { *x2 = nx; *y1 = ny; }
            2 => { *x2 = nx; *y2 = ny; }
            3 => { *x1 = nx; *y2 = ny; }
            _ => {}
        },
        DrawShape::Circle { cx, cy, r, .. } => {
            *r = ((nx - *cx).powi(2) + (ny - *cy).powi(2)).sqrt().max(0.2);
        }
        DrawShape::Line { x1, y1, x2, y2, .. } => match handle_idx {
            0 => { *x1 = nx; *y1 = ny; }
            1 => { *x2 = nx; *y2 = ny; }
            _ => {}
        },
        _ => {}
    }
}

fn hit_test_shapes(shapes: &[DrawShape], x: f32, y: f32) -> Option<usize> {
    for (idx, sh) in shapes.iter().enumerate().rev() {
        let (min_x, min_y, max_x, max_y) = sh.bounds();
        let pad = 0.22;
        if x >= min_x - pad && x <= max_x + pad && y >= min_y - pad && y <= max_y + pad {
            return Some(idx);
        }
    }
    None
}

fn paint_selection_handles(painter: &egui::Painter, origin: Rect, scale: f32, shape: &DrawShape) {
    let to_screen = |x: f32, y: f32| Pos2::new(origin.left() + x * scale, origin.top() + y * scale);
    let (min_x, min_y, max_x, max_y) = shape.bounds();
    let sel_rect = Rect::from_two_pos(to_screen(min_x, min_y), to_screen(max_x, max_y)).expand(4.0);
    let sel_color = Color32::from_rgb(29, 94, 216);
    painter.rect_stroke(sel_rect, Rounding::same(2.0), Stroke::new(1.2, sel_color));

    for (hx, hy) in shape_handles(shape) {
        let p = to_screen(hx, hy);
        let hr = Rect::from_center_size(p, Vec2::splat(9.0));
        painter.rect_filled(hr, Rounding::same(2.0), Color32::WHITE);
        painter.rect_stroke(hr, Rounding::same(2.0), Stroke::new(1.5, sel_color));
    }
}

fn make_drag_shape(
    tool: DrawTool,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: DrawColor,
    label_text: &str,
) -> Option<DrawShape> {
    let dist = ((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt();
    if dist < 0.15 {
        return None;
    }
    match tool {
        DrawTool::Rect => Some(DrawShape::Rect {
            x1: x1.min(x2),
            y1: y1.min(y2),
            x2: x1.max(x2),
            y2: y1.max(y2),
            color,
            label: label_text.trim().to_string(),
        }),
        DrawTool::Circle => Some(DrawShape::Circle {
            cx: x1,
            cy: y1,
            r: dist,
            color,
            label: label_text.trim().to_string(),
        }),
        DrawTool::Arrow => Some(DrawShape::Line {
            x1,
            y1,
            x2,
            y2,
            arrow: true,
            color,
        }),
        DrawTool::Line => Some(DrawShape::Line {
            x1,
            y1,
            x2,
            y2,
            arrow: false,
            color,
        }),
        _ => None,
    }
}

pub fn paint_shape(painter: &egui::Painter, origin: Rect, scale: f32, shape: &DrawShape) {
    let to_screen = |x: f32, y: f32| Pos2::new(origin.left() + x * scale, origin.top() + y * scale);

    match shape {
        DrawShape::Rect {
            x1,
            y1,
            x2,
            y2,
            color,
            label,
        } => {
            let r = Rect::from_two_pos(to_screen(*x1, *y1), to_screen(*x2, *y2));
            let c = color.egui_color();
            painter.rect_filled(r, Rounding::same(2.0), c.linear_multiply(0.08));
            painter.rect_stroke(r, Rounding::same(2.0), Stroke::new(1.8, c));
            if !label.is_empty() {
                painter.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional((12.0 * (scale / 55.0)).clamp(9.0, 14.0)),
                    c,
                );
            }
        }
        DrawShape::Circle {
            cx,
            cy,
            r,
            color,
            label,
        } => {
            let center = to_screen(*cx, *cy);
            let rad = r * scale;
            let c = color.egui_color();
            painter.circle_filled(center, rad, c.linear_multiply(0.08));
            painter.circle_stroke(center, rad, Stroke::new(1.8, c));
            if !label.is_empty() {
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional((12.0 * (scale / 55.0)).clamp(9.0, 14.0)),
                    c,
                );
            }
        }
        DrawShape::Line {
            x1,
            y1,
            x2,
            y2,
            arrow,
            color,
        } => {
            let p1 = to_screen(*x1, *y1);
            let p2 = to_screen(*x2, *y2);
            let c = color.egui_color();
            painter.line_segment([p1, p2], Stroke::new(1.8, c));
            if *arrow {
                let d = p2 - p1;
                let len = d.length();
                if len > 2.0 {
                    let u = d / len;
                    let perp = Vec2::new(-u.y, u.x);
                    let left = p2 - u * 10.0 + perp * 5.0;
                    let right = p2 - u * 10.0 - perp * 5.0;
                    painter.add(egui::Shape::convex_polygon(
                        vec![p2, left, right],
                        c,
                        Stroke::NONE,
                    ));
                }
            }
        }
        DrawShape::Freehand {
            points,
            color,
            stroke_width,
        } => {
            if points.len() >= 2 {
                let pts: Vec<Pos2> = points.iter().map(|&(x, y)| to_screen(x, y)).collect();
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(*stroke_width, color.egui_color()),
                ));
            }
        }
        DrawShape::Label { x, y, text, color } => {
            painter.text(
                to_screen(*x, *y),
                Align2::CENTER_CENTER,
                text,
                FontId::proportional((12.0 * (scale / 55.0)).clamp(9.0, 14.0)),
                color.egui_color(),
            );
        }
    }
}
