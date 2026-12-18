use crate::latex::ast::{ChartKind, ChartSeries, DrawColor};
use crate::typesetter::{estimate_width, sanitize_pdf_ascii, FontStyle, LayoutElement, PositionedRun};

/// Pure-Rust scientific chart layout generator (Line, Bar, Scatter) emitting vector
/// `LayoutElement` primitives for Desktop Preview, WebUI SVG Preview, and PDF 1.4 export.
#[allow(clippy::too_many_arguments)]
pub fn layout_chart(
    out: &mut Vec<LayoutElement>,
    origin_x: f32,
    origin_y: f32,
    box_w: f32,
    box_h: f32,
    title: &str,
    x_label: &str,
    y_label: &str,
    kind: ChartKind,
    show_grid: bool,
    series: &[ChartSeries],
) {
    // Outer soft frame
    out.push(LayoutElement::Rect {
        x: origin_x,
        y: origin_y,
        w: box_w,
        h: box_h,
        stroke: 0.4,
        fill: false,
        color: DrawColor::Gray,
    });

    // Title
    if !title.trim().is_empty() {
        let tw = estimate_width(title.trim(), 10.5, FontStyle::Bold);
        out.push(LayoutElement::Text(PositionedRun {
            x_pt: origin_x + (box_w - tw) * 0.5,
            y_pt: origin_y + 6.0,
            size_pt: 10.5,
            style: FontStyle::Bold,
            color: DrawColor::Black,
            pdf_text: sanitize_pdf_ascii(title.trim()),
            text: title.trim().to_string(),
        }));
    }

    let pad_left = 44.0;
    let pad_right = 18.0;
    let pad_top = if title.trim().is_empty() { 16.0 } else { 26.0 };
    let pad_bottom = 34.0;

    let plot_x = origin_x + pad_left;
    let plot_y = origin_y + pad_top;
    let plot_w = (box_w - pad_left - pad_right).max(60.0);
    let plot_h = (box_h - pad_top - pad_bottom).max(50.0);

    // Compute data bounds across all series
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for s in series {
        for &(x, y) in &s.points {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }

    if !min_x.is_finite() {
        min_x = 0.0;
        max_x = 1.0;
        min_y = 0.0;
        max_y = 1.0;
    }
    if kind == ChartKind::Bar {
        min_y = min_y.min(0.0);
    }
    if (max_x - min_x).abs() < 1e-4 {
        min_x -= 1.0;
        max_x += 1.0;
    }
    if (max_y - min_y).abs() < 1e-4 {
        min_y -= 1.0;
        max_y += 1.0;
    }

    let map_x = |x: f32| -> f32 {
        let t = (x - min_x) / (max_x - min_x);
        plot_x + t * plot_w
    };
    let map_y = |y: f32| -> f32 {
        let t = (y - min_y) / (max_y - min_y);
        plot_y + plot_h - t * plot_h
    };

    // Gridlines + axis ticks (4 divisions)
    let ticks = 4usize;
    for i in 0..=ticks {
        let frac = i as f32 / ticks as f32;
        let gy = plot_y + plot_h - frac * plot_h;
        let gx = plot_x + frac * plot_w;

        if show_grid && i > 0 && i < ticks {
            out.push(LayoutElement::Line {
                x1: plot_x,
                y1: gy,
                x2: plot_x + plot_w,
                y2: gy,
                thickness: 0.35,
                arrow: false,
                color: DrawColor::Gray,
            });
            out.push(LayoutElement::Line {
                x1: gx,
                y1: plot_y,
                x2: gx,
                y2: plot_y + plot_h,
                thickness: 0.35,
                arrow: false,
                color: DrawColor::Gray,
            });
        }

        // Y tick label
        let y_val = min_y + frac * (max_y - min_y);
        let y_lbl = format_tick(y_val);
        let yw = estimate_width(&y_lbl, 8.0, FontStyle::Regular);
        out.push(LayoutElement::Text(PositionedRun {
            x_pt: (plot_x - yw - 5.0).max(origin_x + 2.0),
            y_pt: gy - 4.0,
            size_pt: 8.0,
            style: FontStyle::Regular,
            color: DrawColor::Gray,
            pdf_text: y_lbl.clone(),
            text: y_lbl,
        }));

        // X tick label
        let x_val = min_x + frac * (max_x - min_x);
        let x_lbl = format_tick(x_val);
        let xw = estimate_width(&x_lbl, 8.0, FontStyle::Regular);
        out.push(LayoutElement::Text(PositionedRun {
            x_pt: gx - xw * 0.5,
            y_pt: plot_y + plot_h + 4.0,
            size_pt: 8.0,
            style: FontStyle::Regular,
            color: DrawColor::Gray,
            pdf_text: x_lbl.clone(),
            text: x_lbl,
        }));
    }

    // Axes
    out.push(LayoutElement::Line {
        x1: plot_x,
        y1: plot_y + plot_h,
        x2: plot_x + plot_w,
        y2: plot_y + plot_h,
        thickness: 0.9,
        arrow: false,
        color: DrawColor::Black,
    });
    out.push(LayoutElement::Line {
        x1: plot_x,
        y1: plot_y,
        x2: plot_x,
        y2: plot_y + plot_h,
        thickness: 0.9,
        arrow: false,
        color: DrawColor::Black,
    });

    // Axis labels
    if !x_label.trim().is_empty() {
        let xw = estimate_width(x_label.trim(), 8.5, FontStyle::Italic);
        out.push(LayoutElement::Text(PositionedRun {
            x_pt: plot_x + (plot_w - xw) * 0.5,
            y_pt: origin_y + box_h - 14.0,
            size_pt: 8.5,
            style: FontStyle::Italic,
            color: DrawColor::Black,
            pdf_text: sanitize_pdf_ascii(x_label.trim()),
            text: x_label.trim().to_string(),
        }));
    }
    if !y_label.trim().is_empty() {
        out.push(LayoutElement::Text(PositionedRun {
            x_pt: origin_x + 4.0,
            y_pt: origin_y + 8.0,
            size_pt: 8.0,
            style: FontStyle::Italic,
            color: DrawColor::Black,
            pdf_text: sanitize_pdf_ascii(y_label.trim()),
            text: y_label.trim().to_string(),
        }));
    }

    // Plot series data
    let series_count = series.len().max(1);
    for (s_idx, s) in series.iter().enumerate() {
        match kind {
            ChartKind::Line => {
                let pts: Vec<(f32, f32)> = s.points.iter().map(|&(x, y)| (map_x(x), map_y(y))).collect();
                if pts.len() >= 2 {
                    out.push(LayoutElement::Polyline {
                        points: pts.clone(),
                        thickness: 1.5,
                        color: s.color,
                    });
                }
                for (px, py) in pts {
                    out.push(LayoutElement::Circle {
                        cx: px,
                        cy: py,
                        r: 2.6,
                        stroke: 0.8,
                        fill: true,
                        color: s.color,
                    });
                }
            }
            ChartKind::Scatter => {
                for &(x, y) in &s.points {
                    out.push(LayoutElement::Circle {
                        cx: map_x(x),
                        cy: map_y(y),
                        r: 3.0,
                        stroke: 0.8,
                        fill: true,
                        color: s.color,
                    });
                }
            }
            ChartKind::Bar => {
                let n = s.points.len().max(1) as f32;
                let group_w = (plot_w / (n + 1.0)).min(42.0);
                let bar_w = (group_w / series_count as f32 * 0.8).max(6.0);
                let base_y = map_y(0.0f32.clamp(min_y, max_y));
                for (i, &(_x, y)) in s.points.iter().enumerate() {
                    let cx = plot_x + ((i as f32 + 0.75) / (n + 0.5)) * plot_w;
                    let bx = cx - group_w * 0.4 + s_idx as f32 * (bar_w + 2.0);
                    let py = map_y(y);
                    let top = py.min(base_y);
                    let h = (base_y - py).abs().max(1.0);
                    out.push(LayoutElement::Rect {
                        x: bx,
                        y: top,
                        w: bar_w,
                        h,
                        stroke: 0.6,
                        fill: true,
                        color: s.color,
                    });
                }
            }
        }
    }

    // Compact legend in top-right of plot area
    let mut leg_y = plot_y + 4.0;
    for s in series {
        if s.name.trim().is_empty() {
            continue;
        }
        let lw = estimate_width(s.name.trim(), 8.0, FontStyle::Regular);
        let lx = (plot_x + plot_w - lw - 16.0).max(plot_x + 4.0);
        out.push(LayoutElement::Rect {
            x: lx,
            y: leg_y + 2.0,
            w: 8.0,
            h: 6.0,
            stroke: 0.5,
            fill: true,
            color: s.color,
        });
        out.push(LayoutElement::Text(PositionedRun {
            x_pt: lx + 12.0,
            y_pt: leg_y,
            size_pt: 8.0,
            style: FontStyle::Regular,
            color: DrawColor::Black,
            pdf_text: sanitize_pdf_ascii(s.name.trim()),
            text: s.name.trim().to_string(),
        }));
        leg_y += 12.0;
    }
}

fn format_tick(v: f32) -> String {
    if (v - v.round()).abs() < 0.01 {
        format!("{:.0}", v.round())
    } else {
        format!("{:.1}", v)
    }
}
