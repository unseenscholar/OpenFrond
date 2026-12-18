use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LatexDocument {
    pub preamble: String,
    pub metadata: DocumentMetadata,
    pub blocks: Vec<BlockNode>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
    pub has_maketitle: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawColor {
    Black,
    Blue,
    Red,
    Green,
    Orange,
    Purple,
    Gray,
    White,
    Custom(u8, u8, u8),
}

impl DrawColor {
    pub const ALL: [Self; 7] = [
        Self::Black,
        Self::Blue,
        Self::Red,
        Self::Green,
        Self::Orange,
        Self::Purple,
        Self::Gray,
    ];

    pub fn tikz_name(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::Blue => "blue",
            Self::Red => "red",
            Self::Green => "teal",
            Self::Orange => "orange",
            Self::Purple => "violet",
            Self::Gray => "gray",
            Self::White => "white",
            Self::Custom(_, _, _) => "black",
        }
    }

    pub fn tikz_color_expr(self) -> String {
        match self {
            Self::Custom(r, g, b) => format!("c{:02X}{:02X}{:02X}", r, g, b),
            other => other.tikz_name().to_string(),
        }
    }

    pub fn from_tikz(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "blue" => Self::Blue,
            "red" => Self::Red,
            "teal" | "green" => Self::Green,
            "orange" => Self::Orange,
            "violet" | "purple" => Self::Purple,
            "gray" | "grey" => Self::Gray,
            "white" => Self::White,
            other => {
                let hex = other.strip_prefix('#').or_else(|| other.strip_prefix('c'));
                if let Some(h) = hex {
                    if h.len() == 6 {
                        if let (Ok(r), Ok(g), Ok(b)) = (
                            u8::from_str_radix(&h[0..2], 16),
                            u8::from_str_radix(&h[2..4], 16),
                            u8::from_str_radix(&h[4..6], 16),
                        ) {
                            return Self::Custom(r, g, b);
                        }
                    }
                }
                Self::Black
            }
        }
    }

    pub fn rgb_f32(self) -> (f32, f32, f32) {
        match self {
            Self::Black => (0.10, 0.11, 0.14),
            Self::Blue => (0.12, 0.36, 0.78),
            Self::Red => (0.78, 0.16, 0.18),
            Self::Green => (0.08, 0.52, 0.38),
            Self::Orange => (0.85, 0.42, 0.08),
            Self::Purple => (0.46, 0.22, 0.72),
            Self::Gray => (0.45, 0.47, 0.52),
            Self::White => (1.0, 1.0, 1.0),
            Self::Custom(r, g, b) => (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0),
        }
    }

    #[cfg(feature = "desktop")]
    pub fn egui_color(self) -> egui::Color32 {
        let (r, g, b) = self.rgb_f32();
        egui::Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }
}

/// Vector shapes drawn in normalized canvas coordinates (cm-like units: e.g. x in 0..10, y in 0..5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DrawShape {
    Rect {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: DrawColor,
        label: String,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        color: DrawColor,
        label: String,
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        arrow: bool,
        color: DrawColor,
    },
    Freehand {
        points: Vec<(f32, f32)>,
        color: DrawColor,
        stroke_width: f32,
    },
    Label {
        x: f32,
        y: f32,
        text: String,
        color: DrawColor,
    },
}

impl DrawShape {
    /// Returns the axis-aligned bounding box (min_x, min_y, max_x, max_y) in canvas units.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        match self {
            Self::Rect { x1, y1, x2, y2, .. } => (x1.min(*x2), y1.min(*y2), x1.max(*x2), y1.max(*y2)),
            Self::Circle { cx, cy, r, .. } => (cx - r, cy - r, cx + r, cy + r),
            Self::Line { x1, y1, x2, y2, .. } => (x1.min(*x2), y1.min(*y2), x1.max(*x2), y1.max(*y2)),
            Self::Freehand { points, .. } => {
                if points.is_empty() {
                    return (0.0, 0.0, 0.0, 0.0);
                }
                let mut min_x = f32::INFINITY;
                let mut min_y = f32::INFINITY;
                let mut max_x = f32::NEG_INFINITY;
                let mut max_y = f32::NEG_INFINITY;
                for &(x, y) in points {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
                (min_x, min_y, max_x, max_y)
            }
            Self::Label { x, y, text, .. } => {
                let half_w = (text.chars().count() as f32 * 0.14).max(0.45);
                (x - half_w, y - 0.28, x + half_w, y + 0.28)
            }
        }
    }

    pub fn translate(&mut self, dx: f32, dy: f32) {
        match self {
            Self::Rect { x1, y1, x2, y2, .. } | Self::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
            Self::Circle { cx, cy, .. } => {
                *cx += dx;
                *cy += dy;
            }
            Self::Freehand { points, .. } => {
                for p in points.iter_mut() {
                    p.0 += dx;
                    p.1 += dy;
                }
            }
            Self::Label { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
        }
    }

    #[allow(dead_code)]
    pub fn color(&self) -> DrawColor {
        match self {
            Self::Rect { color, .. }
            | Self::Circle { color, .. }
            | Self::Line { color, .. }
            | Self::Freehand { color, .. }
            | Self::Label { color, .. } => *color,
        }
    }

    #[allow(dead_code)]
    pub fn set_color(&mut self, new_color: DrawColor) {
        match self {
            Self::Rect { color, .. }
            | Self::Circle { color, .. }
            | Self::Line { color, .. }
            | Self::Freehand { color, .. }
            | Self::Label { color, .. } => *color = new_color,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChartKind {
    Line,
    Bar,
    Scatter,
}

impl ChartKind {
    pub const ALL: [Self; 3] = [Self::Line, Self::Bar, Self::Scatter];

    pub fn label(self) -> &'static str {
        match self {
            Self::Line => "Line Chart",
            Self::Bar => "Bar Chart",
            Self::Scatter => "Scatter Plot",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartSeries {
    pub name: String,
    pub color: DrawColor,
    pub points: Vec<(f32, f32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BlockNode {
    Heading {
        level: HeadingLevel,
        numbered: bool,
        text: String,
        #[serde(default)]
        label: String,
    },
    Paragraph {
        text: String,
    },
    DisplayMath {
        latex: String,
        numbered: bool,
        #[serde(default)]
        label: String,
    },
    List {
        ordered: bool,
        items: Vec<String>,
    },
    Figure {
        path: String,
        caption: String,
        label: String,
        width: String,
    },
    Drawing {
        caption: String,
        label: String,
        canvas_w: f32,
        canvas_h: f32,
        shapes: Vec<DrawShape>,
        #[serde(default)]
        raw_tikz: Option<String>,
    },
    Chart {
        title: String,
        caption: String,
        label: String,
        kind: ChartKind,
        x_label: String,
        y_label: String,
        show_grid: bool,
        series: Vec<ChartSeries>,
    },
    Table {
        caption: String,
        #[serde(default)]
        label: String,
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    RawLatex {
        code: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HeadingLevel {
    Section,
    Subsection,
    Subsubsection,
}

impl HeadingLevel {
    pub fn command(self, numbered: bool) -> &'static str {
        match (self, numbered) {
            (Self::Section, true) => "\\section",
            (Self::Section, false) => "\\section*",
            (Self::Subsection, true) => "\\subsection",
            (Self::Subsection, false) => "\\subsection*",
            (Self::Subsubsection, true) => "\\subsubsection",
            (Self::Subsubsection, false) => "\\subsubsection*",
        }
    }

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            Self::Section => "Section (H1)",
            Self::Subsection => "Subsection (H2)",
            Self::Subsubsection => "Subsubsection (H3)",
        }
    }
}

/// Ramer-Douglas-Peucker polyline simplification for clean freehand TikZ paths.
pub fn simplify_polyline(points: &[(f32, f32)], epsilon: f32) -> Vec<(f32, f32)> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let first = points[0];
    let last = points[points.len() - 1];
    let mut max_dist = 0.0f32;
    let mut max_idx = 0usize;

    for (i, &p) in points.iter().enumerate().skip(1).take(points.len() - 2) {
        let d = point_segment_distance(p, first, last);
        if d > max_dist {
            max_dist = d;
            max_idx = i;
        }
    }

    if max_dist > epsilon {
        let mut left = simplify_polyline(&points[..=max_idx], epsilon);
        let right = simplify_polyline(&points[max_idx..], epsilon);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

fn point_segment_distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let len_sq = dx * dx + dy * dy;
    if len_sq <= 1e-8 {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.0 + t * dx;
    let proj_y = a.1 + t * dy;
    ((p.0 - proj_x).powi(2) + (p.1 - proj_y).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rdp_simplifies_collinear_freehand_points() {
        let pts = vec![(0.0, 0.0), (1.0, 0.01), (2.0, -0.01), (3.0, 0.0), (3.0, 2.0)];
        let simp = simplify_polyline(&pts, 0.05);
        assert_eq!(simp.len(), 3);
        assert_eq!(simp[0], (0.0, 0.0));
        assert_eq!(simp[1], (3.0, 0.0));
        assert_eq!(simp[2], (3.0, 2.0));
    }
}
