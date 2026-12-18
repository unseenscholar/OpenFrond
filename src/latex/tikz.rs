use crate::latex::ast::DrawColor;
use crate::typesetter::{FontStyle, LayoutElement, PositionedRun};
use std::collections::HashMap;

const PT_PER_CM: f32 = 28.346457;
const PT_PER_MM: f32 = 2.8346457;
const PT_PER_IN: f32 = 72.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeAnchor {
    Center,
    East,
    West,
    North,
    South,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

#[derive(Debug, Clone, Copy)]
struct NodeBox {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

impl NodeBox {
    fn anchor_point(&self, anchor: &str) -> (f32, f32) {
        let cx = (self.min_x + self.max_x) * 0.5;
        let cy = (self.min_y + self.max_y) * 0.5;
        match anchor.trim().to_ascii_lowercase().as_str() {
            "east" => (self.max_x, cy),
            "west" => (self.min_x, cy),
            "north" => (cx, self.max_y),
            "south" => (cx, self.min_y),
            "north east" => (self.max_x, self.max_y),
            "north west" => (self.min_x, self.max_y),
            "south east" => (self.max_x, self.min_y),
            "south west" => (self.min_x, self.min_y),
            _ => (cx, cy),
        }
    }
}

#[derive(Debug, Clone)]
struct HatchPattern {
    angle_deg: f32,
    distance_pt: f32,
    line_width_pt: f32,
    color: DrawColor,
}

#[derive(Debug, Clone)]
struct ResolvedStyle {
    color: DrawColor,
    fill_color: Option<DrawColor>,
    draw_color: Option<DrawColor>,
    line_width_pt: f32,
    dash_pattern_pt: Vec<f32>,
    arrow_end: bool,
    arrow_start: bool,
    arrow_len_pt: f32,
    arrow_width_pt: f32,
    hatch: Option<HatchPattern>,
    anchor: NodeAnchor,
    font_size_pt: f32,
    font_style: FontStyle,
    inner_sep_pt: f32,
}

impl Default for ResolvedStyle {
    fn default() -> Self {
        Self {
            color: DrawColor::Black,
            fill_color: None,
            draw_color: None,
            line_width_pt: 0.6,
            dash_pattern_pt: Vec::new(),
            arrow_end: false,
            arrow_start: false,
            arrow_len_pt: 5.5,
            arrow_width_pt: 3.5,
            hatch: None,
            anchor: NodeAnchor::Center,
            font_size_pt: 10.0,
            font_style: FontStyle::Regular,
            inner_sep_pt: 3.0,
        }
    }
}

#[derive(Debug, Clone)]
struct TikzSubpath {
    points: Vec<(f32, f32)>,
    closed: bool,
}

#[derive(Debug, Clone)]
enum TikzOp {
    Path {
        subpaths: Vec<TikzSubpath>,
        style: ResolvedStyle,
        is_fill: bool,
        is_draw: bool,
    },
    Text {
        box_pt: NodeBox,
        text: String,
        style: ResolvedStyle,
    },
}

/// Returns true if a `tikzpicture` uses advanced TikZ constructs that should be
/// preserved verbatim and rendered by the native TikZ engine rather than reduced
/// to basic interactive canvas shapes.
pub fn is_advanced_tikz(raw: &str) -> bool {
    let markers = [
        "\\def\\",
        "\\foreach",
        "/.style",
        "\\fill",
        "\\filldraw",
        "\\path",
        "\\coordinate",
        "controls",
        "arc ",
        "arc[",
        "arc(",
        "pattern",
        "dash pattern",
        "dashed",
        "dotted",
        "cycle",
        "anchor=",
        "Stealth",
        "Latex",
        "x=",
        "y=",
        "scale=",
    ];
    markers.iter().any(|m| raw.contains(m))
}

/// Compiles a TikZ `tikzpicture` block into page-space `LayoutElement`s fitted inside
/// `(max_w_pt, max_h_pt)` starting at `(target_ox, target_oy)`.
/// Returns `(elements, rendered_width_pt, rendered_height_pt)`.
pub fn compile_tikz(
    raw_tikz: &str,
    target_ox: f32,
    target_oy: f32,
    max_w_pt: f32,
    max_h_pt: f32,
) -> (Vec<LayoutElement>, f32, f32) {
    let stripped = strip_tikz_comments(raw_tikz);
    let (pic_opts, body_raw) = extract_tikzpicture_parts(&stripped);

    let mut x_unit_pt = PT_PER_CM;
    let mut y_unit_pt = PT_PER_CM;
    let mut global_scale = 1.0_f32;
    let mut styles: HashMap<String, String> = HashMap::new();
    let mut every_node_style = String::new();

    for entry in split_top_level(&pic_opts, ',') {
        let e = entry.trim();
        if e.is_empty() {
            continue;
        }
        if let Some(rest) = e.strip_prefix("x=") {
            if let Some(v) = parse_len_pt(rest, PT_PER_CM) {
                x_unit_pt = v;
            }
        } else if let Some(rest) = e.strip_prefix("y=") {
            if let Some(v) = parse_len_pt(rest, PT_PER_CM) {
                y_unit_pt = v;
            }
        } else if let Some(rest) = e.strip_prefix("scale=") {
            if let Ok(v) = rest.trim().parse::<f32>() {
                if v > 0.05 && v < 50.0 {
                    global_scale = v;
                }
            }
        } else if let Some((lhs, rhs)) = split_once_top_level(e, '=') {
            let key = lhs.trim();
            let val = strip_outer_braces(rhs.trim());
            if key == "every node/.style" {
                every_node_style = val.to_string();
            } else if let Some(name) = key.strip_suffix("/.style") {
                styles.insert(name.trim().to_string(), val.to_string());
            }
        }
    }

    x_unit_pt *= global_scale;
    y_unit_pt *= global_scale;

    let expanded = expand_defs_and_foreach(&body_raw);
    let statements = split_statements(&expanded);

    let mut nodes: HashMap<String, NodeBox> = HashMap::new();
    let mut ops: Vec<TikzOp> = Vec::new();

    for stmt in statements {
        let s = stmt.trim();
        if s.is_empty() {
            continue;
        }
        if let Some(rest) = strip_cmd(s, "\\node") {
            if let Some(op) = parse_node_stmt(
                rest,
                &styles,
                &every_node_style,
                &mut nodes,
                x_unit_pt,
                y_unit_pt,
            ) {
                ops.push(op);
            }
        } else if let Some(rest) = strip_cmd(s, "\\coordinate") {
            parse_coordinate_stmt(rest, &mut nodes, x_unit_pt, y_unit_pt);
        } else if let Some(rest) = strip_cmd(s, "\\filldraw") {
            if let Some(op) =
                parse_path_stmt(rest, true, true, &styles, &nodes, x_unit_pt, y_unit_pt)
            {
                ops.push(op);
            }
        } else if let Some(rest) = strip_cmd(s, "\\fill") {
            if let Some(op) =
                parse_path_stmt(rest, true, false, &styles, &nodes, x_unit_pt, y_unit_pt)
            {
                ops.push(op);
            }
        } else if let Some(rest) = strip_cmd(s, "\\draw") {
            if let Some(op) =
                parse_path_stmt(rest, false, true, &styles, &nodes, x_unit_pt, y_unit_pt)
            {
                ops.push(op);
            }
        } else if let Some(rest) = strip_cmd(s, "\\path") {
            let (opts_raw, _) = take_balanced_brackets(rest);
            let is_fill = opts_raw.contains("fill") || opts_raw.contains("pattern");
            let is_draw = opts_raw.contains("draw");
            if is_fill || is_draw {
                if let Some(op) = parse_path_stmt(
                    rest, is_fill, is_draw, &styles, &nodes, x_unit_pt, y_unit_pt,
                ) {
                    ops.push(op);
                }
            }
        }
    }

    if ops.is_empty() {
        return (Vec::new(), 0.0, 0.0);
    }

    // Compute tight bounding box in TikZ pt coordinates (+Y up)
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;

    for op in &ops {
        match op {
            TikzOp::Path { subpaths, .. } => {
                for sp in subpaths {
                    for &(x, y) in &sp.points {
                        min_x = min_x.min(x);
                        min_y = min_y.min(y);
                        max_x = max_x.max(x);
                        max_y = max_y.max(y);
                    }
                }
            }
            TikzOp::Text { box_pt, .. } => {
                min_x = min_x.min(box_pt.min_x);
                min_y = min_y.min(box_pt.min_y);
                max_x = max_x.max(box_pt.max_x);
                max_y = max_y.max(box_pt.max_y);
            }
        }
    }

    if !min_x.is_finite() || !min_y.is_finite() {
        return (Vec::new(), 0.0, 0.0);
    }

    let pad = 8.0_f32;
    min_x -= pad;
    min_y -= pad;
    max_x += pad;
    max_y += pad;

    let raw_w = (max_x - min_x).max(20.0);
    let raw_h = (max_y - min_y).max(20.0);
    let scale = (max_w_pt / raw_w).min(max_h_pt / raw_h).min(1.0);
    let rendered_w = raw_w * scale;
    let rendered_h = raw_h * scale;

    let map_pt = |tx: f32, ty: f32| -> (f32, f32) {
        (
            target_ox + (tx - min_x) * scale,
            target_oy + (max_y - ty) * scale,
        )
    };

    let mut elements = Vec::new();

    for op in &ops {
        match op {
            TikzOp::Path {
                subpaths,
                style,
                is_fill,
                is_draw,
            } => {
                for sp in subpaths {
                    if sp.points.is_empty() {
                        continue;
                    }
                    let pts_page: Vec<(f32, f32)> =
                        sp.points.iter().map(|&(x, y)| map_pt(x, y)).collect();

                    if *is_fill && pts_page.len() >= 3 {
                        if let Some(ref hatch) = style.hatch {
                            let step = (hatch.distance_pt * scale).max(1.5);
                            let lw = (hatch.line_width_pt * scale).max(0.35);
                            // Negate angle because page Y points downward while TikZ Y points upward
                            let segs = generate_hatch_lines(&pts_page, -hatch.angle_deg, step);
                            for ((x1, y1), (x2, y2)) in segs {
                                elements.push(LayoutElement::Line {
                                    x1,
                                    y1,
                                    x2,
                                    y2,
                                    thickness: lw,
                                    arrow: false,
                                    color: hatch.color,
                                });
                            }
                        } else {
                            let fc = style.fill_color.unwrap_or(style.color);
                            elements.push(LayoutElement::Polygon {
                                points: pts_page.clone(),
                                stroke: 0.0,
                                fill: true,
                                color: fc,
                            });
                        }
                    }

                    if *is_draw && pts_page.len() >= 2 {
                        let dc = style.draw_color.unwrap_or(style.color);
                        let lw = (style.line_width_pt * scale).max(0.35);
                        let mut stroke_pts = pts_page.clone();
                        if sp.closed && stroke_pts.first() != stroke_pts.last() {
                            stroke_pts.push(stroke_pts[0]);
                        }

                        if !style.dash_pattern_pt.is_empty() {
                            let scaled_dashes: Vec<f32> = style
                                .dash_pattern_pt
                                .iter()
                                .map(|&d| (d * scale).max(0.6))
                                .collect();
                            for seg in apply_dash_pattern(&stroke_pts, &scaled_dashes) {
                                if seg.len() >= 2 {
                                    elements.push(LayoutElement::Polyline {
                                        points: seg,
                                        thickness: lw,
                                        color: dc,
                                    });
                                }
                            }
                        } else {
                            elements.push(LayoutElement::Polyline {
                                points: stroke_pts.clone(),
                                thickness: lw,
                                color: dc,
                            });
                        }

                        if style.arrow_end {
                            if let Some(head) = build_arrow_polygon(
                                &stroke_pts,
                                true,
                                (style.arrow_len_pt * scale).max(3.5),
                                (style.arrow_width_pt * scale).max(2.2),
                            ) {
                                elements.push(LayoutElement::Polygon {
                                    points: head,
                                    stroke: 0.0,
                                    fill: true,
                                    color: dc,
                                });
                            }
                        }
                        if style.arrow_start {
                            if let Some(head) = build_arrow_polygon(
                                &stroke_pts,
                                false,
                                (style.arrow_len_pt * scale).max(3.5),
                                (style.arrow_width_pt * scale).max(2.2),
                            ) {
                                elements.push(LayoutElement::Polygon {
                                    points: head,
                                    stroke: 0.0,
                                    fill: true,
                                    color: dc,
                                });
                            }
                        }
                    }
                }
            }
            TikzOp::Text {
                box_pt,
                text,
                style,
            } => {
                if text.trim().is_empty() {
                    continue;
                }
                let size_pt = (style.font_size_pt * scale).max(5.5);
                let (p_left, p_top) = map_pt(box_pt.min_x, box_pt.max_y);
                let (p_right, p_bot) = map_pt(box_pt.max_x, box_pt.min_y);
                let box_w = p_right - p_left;
                let box_h = p_bot - p_top;
                let est_w = estimate_tikz_text_w(text, size_pt);
                let tx = p_left + (box_w - est_w) * 0.5;
                let ty = p_top + (box_h - size_pt) * 0.5;
                elements.push(LayoutElement::Text(PositionedRun {
                    x_pt: tx,
                    y_pt: ty,
                    size_pt,
                    style: style.font_style,
                    color: style.color,
                    pdf_text: sanitize_ascii(text),
                    text: text.clone(),
                }));
            }
        }
    }

    (elements, rendered_w, rendered_h)
}

fn strip_tikz_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for line in input.lines() {
        let mut prev_bs = false;
        let mut cut = line.len();
        for (idx, ch) in line.char_indices() {
            if ch == '%' && !prev_bs {
                cut = idx;
                break;
            }
            prev_bs = ch == '\\' && !prev_bs;
        }
        out.push_str(&line[..cut]);
        out.push('\n');
    }
    out
}

fn extract_tikzpicture_parts(s: &str) -> (String, String) {
    let after_begin = if let Some(idx) = s.find("\\begin{tikzpicture}") {
        &s[idx + "\\begin{tikzpicture}".len()..]
    } else {
        s
    };
    let without_end = if let Some(end_idx) = after_begin.rfind("\\end{tikzpicture}") {
        &after_begin[..end_idx]
    } else {
        after_begin
    };
    let (opts, body) = take_balanced_brackets(without_end);
    (opts, body.to_string())
}

fn take_balanced_brackets(s: &str) -> (String, &str) {
    let trimmed = s.trim_start();
    if !trimmed.starts_with('[') {
        return (String::new(), trimmed);
    }
    let mut b_depth = 0usize;
    let mut c_depth = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '{' => c_depth += 1,
            '}' => c_depth = c_depth.saturating_sub(1),
            '[' if c_depth == 0 => b_depth += 1,
            ']' if c_depth == 0 => {
                b_depth = b_depth.saturating_sub(1);
                if b_depth == 0 {
                    return (trimmed[1..idx].to_string(), trimmed[idx + 1..].trim_start());
                }
            }
            _ => {}
        }
    }
    (String::new(), trimmed)
}

fn take_balanced_braces(s: &str) -> Option<(String, &str)> {
    let trimmed = s.trim_start();
    if !trimmed.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((trimmed[1..idx].to_string(), trimmed[idx + 1..].trim_start()));
                }
            }
            _ => {}
        }
    }
    None
}

fn take_balanced_parens(s: &str) -> Option<(String, &str)> {
    let trimmed = s.trim_start();
    if !trimmed.starts_with('(') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((trimmed[1..idx].to_string(), trimmed[idx + 1..].trim_start()));
                }
            }
            _ => {}
        }
    }
    None
}

fn strip_outer_braces(s: &str) -> &str {
    let t = s.trim();
    if t.starts_with('{') && t.ends_with('}') && t.len() >= 2 {
        if let Some((inner, rest)) = take_balanced_braces(t) {
            if rest.is_empty() && inner.len() == t.len() - 2 {
                return &t[1..t.len() - 1];
            }
        }
    }
    t
}

fn split_top_level(s: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut b_depth = 0usize;
    let mut c_depth = 0usize;
    let mut p_depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => c_depth += 1,
            '}' => c_depth = c_depth.saturating_sub(1),
            '[' => b_depth += 1,
            ']' => b_depth = b_depth.saturating_sub(1),
            '(' => p_depth += 1,
            ')' => p_depth = p_depth.saturating_sub(1),
            c if c == sep && b_depth == 0 && c_depth == 0 && p_depth == 0 => {
                parts.push(s[start..idx].to_string());
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    if start <= s.len() {
        parts.push(s[start..].to_string());
    }
    parts
}

fn split_once_top_level(s: &str, sep: char) -> Option<(&str, &str)> {
    let mut b_depth = 0usize;
    let mut c_depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => c_depth += 1,
            '}' => c_depth = c_depth.saturating_sub(1),
            '[' => b_depth += 1,
            ']' => b_depth = b_depth.saturating_sub(1),
            c if c == sep && b_depth == 0 && c_depth == 0 => {
                return Some((&s[..idx], &s[idx + ch.len_utf8()..]));
            }
            _ => {}
        }
    }
    None
}

fn expand_defs_and_foreach(body: &str) -> String {
    let mut macros: HashMap<String, String> = HashMap::new();
    let mut out = String::with_capacity(body.len());
    let mut rest = body;

    while !rest.is_empty() {
        if let Some(after_def) = rest.strip_prefix("\\def") {
            let trimmed = after_def.trim_start();
            if let Some(after_bs) = trimmed.strip_prefix('\\') {
                let name_len = after_bs
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '@')
                    .unwrap_or(after_bs.len());
                let name = &after_bs[..name_len];
                if let Some((macro_body, next_rest)) = take_balanced_braces(&after_bs[name_len..]) {
                    macros.insert(format!("\\{}", name), macro_body);
                    rest = next_rest;
                    continue;
                }
            }
        }

        if let Some(after_fe) = rest.strip_prefix("\\foreach") {
            if let Some(in_pos) = after_fe.find(" in ") {
                let vars_raw = after_fe[..in_pos].trim();
                let vars: Vec<&str> = vars_raw.split('/').map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
                let after_in = &after_fe[in_pos + 4..];
                if let Some((items_raw, after_items)) = take_balanced_braces(after_in) {
                    if let Some((loop_body, next_rest)) = take_balanced_braces(after_items) {
                        for item in items_raw.split(',') {
                            let item_t = item.trim();
                            if item_t.is_empty() {
                                continue;
                            }
                            let vals: Vec<&str> = item_t.split('/').map(|v| v.trim()).collect();
                            if vals.len() >= vars.len() {
                                let mut pairs: Vec<(&str, &str)> = vars
                                    .iter()
                                    .copied()
                                    .zip(vals.iter().copied())
                                    .collect();
                                pairs.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
                                let mut instance = loop_body.clone();
                                for (k, v) in pairs {
                                    instance = replace_macro_token(&instance, k, v);
                                }
                                out.push_str(&instance);
                                out.push('\n');
                            }
                        }
                        rest = next_rest;
                        continue;
                    }
                }
            }
        }

        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }

    // Expand \def macros across the body (up to 4 passes)
    if !macros.is_empty() {
        let mut keys: Vec<String> = macros.keys().cloned().collect();
        keys.sort_by(|a, b| b.len().cmp(&a.len()));
        for _ in 0..4 {
            let mut changed = false;
            for k in &keys {
                if out.contains(k.as_str()) {
                    let next = replace_macro_token(&out, k, &macros[k]);
                    if next != out {
                        out = next;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    out
}

fn replace_macro_token(haystack: &str, token: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(haystack.len());
    let mut rest = haystack;
    while let Some(pos) = rest.find(token) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + token.len()..];
        let boundary_ok = match after.chars().next() {
            None => true,
            Some(c) => !c.is_ascii_alphabetic(),
        };
        if boundary_ok {
            out.push_str(replacement);
        } else {
            out.push_str(token);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

fn split_statements(s: &str) -> Vec<String> {
    split_top_level(s, ';')
        .into_iter()
        .map(|part| part.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn strip_cmd<'a>(stmt: &'a str, cmd: &str) -> Option<&'a str> {
    let rest = stmt.strip_prefix(cmd)?;
    match rest.chars().next() {
        None => Some(rest),
        Some(c) if !c.is_ascii_alphabetic() => Some(rest),
        _ => None,
    }
}

fn resolve_style(
    opts_raw: &str,
    styles: &HashMap<String, String>,
    extra_base: &str,
) -> ResolvedStyle {
    let mut combined = String::new();
    if !extra_base.trim().is_empty() {
        combined.push_str(extra_base);
        combined.push(',');
    }
    combined.push_str(opts_raw);

    let flat_tokens = expand_style_tokens(&combined, styles, 0);
    let mut st = ResolvedStyle::default();
    let mut pattern_color: Option<DrawColor> = None;

    for tok in flat_tokens {
        let t = tok.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(c) = parse_color_name(t) {
            st.color = c;
            continue;
        }
        match t {
            "ultra thin" => st.line_width_pt = 0.2,
            "very thin" => st.line_width_pt = 0.3,
            "thin" => st.line_width_pt = 0.4,
            "semithick" => st.line_width_pt = 0.6,
            "thick" => st.line_width_pt = 0.85,
            "very thick" => st.line_width_pt = 1.2,
            "ultra thick" => st.line_width_pt = 1.6,
            "dashed" => st.dash_pattern_pt = vec![3.0, 3.0],
            "dotted" => st.dash_pattern_pt = vec![1.0, 2.0],
            "dash dot" => st.dash_pattern_pt = vec![4.0, 2.0, 1.0, 2.0],
            "->" => st.arrow_end = true,
            "<-" => st.arrow_start = true,
            "<->" => {
                st.arrow_start = true;
                st.arrow_end = true;
            }
            _ => {}
        }

        if t.starts_with("-{") || t.starts_with("-stealth") || t.starts_with("-latex") {
            st.arrow_end = true;
            if let Some(len) = extract_kv_len_pt(t, "length=") {
                st.arrow_len_pt = len;
            }
            if let Some(wid) = extract_kv_len_pt(t, "width=") {
                st.arrow_width_pt = wid;
            }
        }

        if let Some((lhs, rhs)) = split_once_top_level(t, '=') {
            let k = lhs.trim();
            let v = strip_outer_braces(rhs.trim());
            match k {
                "color" => {
                    if let Some(c) = parse_color_name(v) {
                        st.color = c;
                    }
                }
                "fill" => {
                    if let Some(c) = parse_color_name(v) {
                        st.fill_color = Some(c);
                    }
                }
                "draw" => {
                    if let Some(c) = parse_color_name(v) {
                        st.draw_color = Some(c);
                    }
                }
                "line width" => {
                    if let Some(w) = parse_len_pt(v, 1.0) {
                        st.line_width_pt = w;
                    }
                }
                "inner sep" => {
                    if let Some(w) = parse_len_pt(v, 1.0) {
                        st.inner_sep_pt = w;
                    }
                }
                "anchor" => {
                    st.anchor = match v.to_ascii_lowercase().as_str() {
                        "east" => NodeAnchor::East,
                        "west" => NodeAnchor::West,
                        "north" => NodeAnchor::North,
                        "south" => NodeAnchor::South,
                        "north east" => NodeAnchor::NorthEast,
                        "north west" => NodeAnchor::NorthWest,
                        "south east" => NodeAnchor::SouthEast,
                        "south west" => NodeAnchor::SouthWest,
                        _ => NodeAnchor::Center,
                    };
                }
                "font" => {
                    if v.contains("\\tiny") {
                        st.font_size_pt = 6.0;
                    } else if v.contains("\\scriptsize") {
                        st.font_size_pt = 7.0;
                    } else if v.contains("\\footnotesize") {
                        st.font_size_pt = 8.0;
                    } else if v.contains("\\small") {
                        st.font_size_pt = 9.0;
                    } else if v.contains("\\normalsize") {
                        st.font_size_pt = 10.0;
                    } else if v.contains("\\Large") {
                        st.font_size_pt = 14.0;
                    } else if v.contains("\\LARGE") {
                        st.font_size_pt = 16.5;
                    } else if v.contains("\\large") {
                        st.font_size_pt = 12.0;
                    } else if v.contains("\\huge") {
                        st.font_size_pt = 19.0;
                    }
                    if v.contains("\\bfseries") {
                        st.font_style = FontStyle::Bold;
                    } else if v.contains("\\itshape") {
                        st.font_style = FontStyle::Italic;
                    }
                }
                "dash pattern" => {
                    let mut dashes = Vec::new();
                    let words: Vec<&str> = v.split_whitespace().collect();
                    let mut wi = 0;
                    while wi + 1 < words.len() {
                        if words[wi] == "on" || words[wi] == "off" {
                            if let Some(len) = parse_len_pt(words[wi + 1], 1.0) {
                                dashes.push(len);
                            }
                            wi += 2;
                        } else {
                            wi += 1;
                        }
                    }
                    if !dashes.is_empty() {
                        st.dash_pattern_pt = dashes;
                    }
                }
                "pattern" => {
                    st.hatch = parse_hatch_pattern(v);
                }
                "pattern color" => {
                    if let Some(c) = parse_color_name(v) {
                        pattern_color = Some(c);
                    }
                }
                _ => {}
            }
        }
    }

    if let (Some(ref mut h), Some(pc)) = (&mut st.hatch, pattern_color) {
        h.color = pc;
    }

    st
}

fn expand_style_tokens(
    opts: &str,
    styles: &HashMap<String, String>,
    depth: usize,
) -> Vec<String> {
    let mut out = Vec::new();
    for part in split_top_level(opts, ',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if depth < 8 {
            if let Some(expanded) = styles.get(p) {
                out.extend(expand_style_tokens(expanded, styles, depth + 1));
                continue;
            }
        }
        out.push(p.to_string());
    }
    out
}

fn parse_hatch_pattern(spec: &str) -> Option<HatchPattern> {
    let t = spec.trim();
    if t.starts_with("Lines") {
        let mut angle = 45.0_f32;
        let mut dist = 5.0_f32;
        let mut lw = 0.5_f32;
        if let Some(b1) = t.find('[') {
            if let Some(b2) = t.rfind(']') {
                for kv in split_top_level(&t[b1 + 1..b2], ',') {
                    if let Some((k, v)) = split_once_top_level(kv.trim(), '=') {
                        match k.trim() {
                            "angle" => {
                                if let Ok(a) = v.trim().parse::<f32>() {
                                    angle = a;
                                }
                            }
                            "distance" => {
                                if let Some(d) = parse_len_pt(v.trim(), 1.0) {
                                    dist = d;
                                }
                            }
                            "line width" => {
                                if let Some(w) = parse_len_pt(v.trim(), 1.0) {
                                    lw = w;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        return Some(HatchPattern {
            angle_deg: angle,
            distance_pt: dist,
            line_width_pt: lw,
            color: DrawColor::Black,
        });
    }
    match t {
        "north east lines" => Some(HatchPattern {
            angle_deg: 45.0,
            distance_pt: 5.0,
            line_width_pt: 0.5,
            color: DrawColor::Black,
        }),
        "north west lines" => Some(HatchPattern {
            angle_deg: -45.0,
            distance_pt: 5.0,
            line_width_pt: 0.5,
            color: DrawColor::Black,
        }),
        "horizontal lines" => Some(HatchPattern {
            angle_deg: 0.0,
            distance_pt: 5.0,
            line_width_pt: 0.5,
            color: DrawColor::Black,
        }),
        "vertical lines" => Some(HatchPattern {
            angle_deg: 90.0,
            distance_pt: 5.0,
            line_width_pt: 0.5,
            color: DrawColor::Black,
        }),
        _ => None,
    }
}

fn parse_node_stmt(
    rest: &str,
    styles: &HashMap<String, String>,
    every_node_style: &str,
    nodes: &mut HashMap<String, NodeBox>,
    x_unit_pt: f32,
    y_unit_pt: f32,
) -> Option<TikzOp> {
    let mut cur = rest.trim_start();
    let mut opts_acc = String::new();
    let mut node_name: Option<String> = None;
    let mut pos_pt: Option<(f32, f32)> = None;
    let mut text = String::new();

    while !cur.is_empty() {
        if cur.starts_with('[') {
            let (o, next) = take_balanced_brackets(cur);
            if !opts_acc.is_empty() {
                opts_acc.push(',');
            }
            opts_acc.push_str(&o);
            cur = next;
        } else if cur.starts_with('(') {
            if let Some((inner, next)) = take_balanced_parens(cur) {
                if node_name.is_none() && !inner.contains(',') {
                    node_name = Some(inner.trim().to_string());
                } else if pos_pt.is_none() {
                    pos_pt = parse_coord_or_node(&inner, nodes, x_unit_pt, y_unit_pt);
                }
                cur = next;
            } else {
                break;
            }
        } else if let Some(after_at) = cur.strip_prefix("at") {
            if after_at.starts_with(|c: char| c.is_whitespace() || c == '(') {
                let t = after_at.trim_start();
                if let Some((inner, next)) = take_balanced_parens(t) {
                    pos_pt = parse_coord_or_node(&inner, nodes, x_unit_pt, y_unit_pt);
                    cur = next;
                    continue;
                }
            }
            break;
        } else if cur.starts_with('{') {
            if let Some((t, next)) = take_balanced_braces(cur) {
                text = clean_node_text(&t);
                cur = next;
            }
            break;
        } else {
            if let Some(ch) = cur.chars().next() {
                cur = &cur[ch.len_utf8()..];
                cur = cur.trim_start();
            } else {
                break;
            }
        }
    }

    let (px, py) = pos_pt?;
    let style = resolve_style(&opts_acc, styles, every_node_style);
    let text_w = estimate_tikz_text_w(&text, style.font_size_pt);
    let box_w = text_w + style.inner_sep_pt * 2.0;
    let box_h = style.font_size_pt + style.inner_sep_pt * 1.6;

    let (cx, cy) = match style.anchor {
        NodeAnchor::Center => (px, py),
        NodeAnchor::East => (px - box_w * 0.5, py),
        NodeAnchor::West => (px + box_w * 0.5, py),
        NodeAnchor::North => (px, py - box_h * 0.5),
        NodeAnchor::South => (px, py + box_h * 0.5),
        NodeAnchor::NorthEast => (px - box_w * 0.5, py - box_h * 0.5),
        NodeAnchor::NorthWest => (px + box_w * 0.5, py - box_h * 0.5),
        NodeAnchor::SouthEast => (px - box_w * 0.5, py + box_h * 0.5),
        NodeAnchor::SouthWest => (px + box_w * 0.5, py + box_h * 0.5),
    };

    let nbox = NodeBox {
        min_x: cx - box_w * 0.5,
        min_y: cy - box_h * 0.5,
        max_x: cx + box_w * 0.5,
        max_y: cy + box_h * 0.5,
    };

    if let Some(name) = node_name {
        nodes.insert(name, nbox);
    }

    Some(TikzOp::Text {
        box_pt: nbox,
        text,
        style,
    })
}

fn parse_coordinate_stmt(
    rest: &str,
    nodes: &mut HashMap<String, NodeBox>,
    x_unit_pt: f32,
    y_unit_pt: f32,
) {
    let (_, after_opts) = take_balanced_brackets(rest);
    if let Some((name, after_name)) = take_balanced_parens(after_opts) {
        let t = after_name.trim_start();
        let after_at = t.strip_prefix("at").unwrap_or(t).trim_start();
        if let Some((coord, _)) = take_balanced_parens(after_at) {
            if let Some((px, py)) = parse_coord_or_node(&coord, nodes, x_unit_pt, y_unit_pt) {
                nodes.insert(
                    name.trim().to_string(),
                    NodeBox {
                        min_x: px,
                        min_y: py,
                        max_x: px,
                        max_y: py,
                    },
                );
            }
        }
    }
}

fn parse_path_stmt(
    rest: &str,
    is_fill: bool,
    is_draw: bool,
    styles: &HashMap<String, String>,
    nodes: &HashMap<String, NodeBox>,
    x_unit_pt: f32,
    y_unit_pt: f32,
) -> Option<TikzOp> {
    let (opts_raw, path_str) = take_balanced_brackets(rest);
    let style = resolve_style(&opts_raw, styles, "");
    let subpaths = parse_tikz_path(path_str, nodes, x_unit_pt, y_unit_pt);
    if subpaths.is_empty() {
        return None;
    }
    Some(TikzOp::Path {
        subpaths,
        style,
        is_fill,
        is_draw,
    })
}

fn parse_tikz_path(
    path_str: &str,
    nodes: &HashMap<String, NodeBox>,
    x_unit_pt: f32,
    y_unit_pt: f32,
) -> Vec<TikzSubpath> {
    let mut subpaths: Vec<TikzSubpath> = Vec::new();
    let mut current: Option<TikzSubpath> = None;
    let mut cur = path_str.trim_start();

    while !cur.is_empty() {
        if cur.starts_with("--") {
            cur = cur[2..].trim_start();
            if cur.starts_with("cycle") {
                if let Some(ref mut sp) = current {
                    sp.closed = true;
                }
                cur = cur["cycle".len()..].trim_start();
                continue;
            }
            if let Some((coord_s, next)) = take_balanced_parens(cur) {
                if let Some(pt) = parse_coord_or_node(&coord_s, nodes, x_unit_pt, y_unit_pt) {
                    if let Some(ref mut sp) = current {
                        sp.points.push(pt);
                    } else {
                        current = Some(TikzSubpath {
                            points: vec![pt],
                            closed: false,
                        });
                    }
                }
                cur = next;
                continue;
            }
        } else if cur.starts_with("..") {
            // Cubic or quadratic Bézier: .. controls (c1) [and (c2)] .. (p_end)
            let after_dots = cur[2..].trim_start();
            if let Some(after_ctrl) = after_dots.strip_prefix("controls") {
                let mut c_cur = after_ctrl.trim_start();
                if let Some((c1_s, next1)) = take_balanced_parens(c_cur) {
                    let c1 = parse_coord_or_node(&c1_s, nodes, x_unit_pt, y_unit_pt);
                    c_cur = next1.trim_start();
                    let mut c2 = c1;
                    if let Some(after_and) = c_cur.strip_prefix("and") {
                        if let Some((c2_s, next2)) = take_balanced_parens(after_and.trim_start()) {
                            c2 = parse_coord_or_node(&c2_s, nodes, x_unit_pt, y_unit_pt);
                            c_cur = next2.trim_start();
                        }
                    }
                    if let Some(after_end_dots) = c_cur.strip_prefix("..") {
                        if let Some((p_end_s, next3)) =
                            take_balanced_parens(after_end_dots.trim_start())
                        {
                            if let (Some(p0), Some(cp1), Some(cp2), Some(p3)) = (
                                current.as_ref().and_then(|sp| sp.points.last().copied()),
                                c1,
                                c2,
                                parse_coord_or_node(&p_end_s, nodes, x_unit_pt, y_unit_pt),
                            ) {
                                if let Some(ref mut sp) = current {
                                    let steps = 20usize;
                                    for k in 1..=steps {
                                        let t = k as f32 / steps as f32;
                                        let u = 1.0 - t;
                                        let x = u * u * u * p0.0
                                            + 3.0 * u * u * t * cp1.0
                                            + 3.0 * u * t * t * cp2.0
                                            + t * t * t * p3.0;
                                        let y = u * u * u * p0.1
                                            + 3.0 * u * u * t * cp1.1
                                            + 3.0 * u * t * t * cp2.1
                                            + t * t * t * p3.1;
                                        sp.points.push((x, y));
                                    }
                                }
                            }
                            cur = next3;
                            continue;
                        }
                    }
                }
            }
            cur = cur[2..].trim_start();
        } else if cur.starts_with("arc")
            && cur[3..]
                .chars()
                .next()
                .map(|c| !c.is_ascii_alphabetic())
                .unwrap_or(true)
        {
            let after_arc = cur[3..].trim_start();
            let mut parsed_arc: Option<(f32, f32, f32, f32, &str)> = None;
            if after_arc.starts_with('[') {
                let (opts, next) = take_balanced_brackets(after_arc);
                let mut start_a = 0.0_f32;
                let mut end_a = 90.0_f32;
                let mut rx = 1.0_f32;
                let mut ry = 1.0_f32;
                for kv in split_top_level(&opts, ',') {
                    if let Some((k, v)) = split_once_top_level(kv.trim(), '=') {
                        match k.trim() {
                            "start angle" => {
                                if let Ok(a) = v.trim().parse::<f32>() {
                                    start_a = a;
                                }
                            }
                            "end angle" => {
                                if let Ok(a) = v.trim().parse::<f32>() {
                                    end_a = a;
                                }
                            }
                            "radius" => {
                                if let Some(r) = parse_len_pt(v.trim(), x_unit_pt) {
                                    rx = r;
                                    ry = r * (y_unit_pt / x_unit_pt);
                                }
                            }
                            "x radius" => {
                                if let Some(r) = parse_len_pt(v.trim(), x_unit_pt) {
                                    rx = r;
                                }
                            }
                            "y radius" => {
                                if let Some(r) = parse_len_pt(v.trim(), y_unit_pt) {
                                    ry = r;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                parsed_arc = Some((start_a, end_a, rx, ry, next));
            } else if after_arc.starts_with('(') {
                if let Some((inner, next)) = take_balanced_parens(after_arc) {
                    let parts: Vec<&str> = inner.split(':').collect();
                    if parts.len() == 3 {
                        if let (Ok(sa), Ok(ea), Some(r)) = (
                            parts[0].trim().parse::<f32>(),
                            parts[1].trim().parse::<f32>(),
                            parse_len_pt(parts[2].trim(), x_unit_pt),
                        ) {
                            parsed_arc = Some((sa, ea, r, r * (y_unit_pt / x_unit_pt), next));
                        }
                    }
                }
            }

            if let Some((start_a, end_a, rx, ry, next)) = parsed_arc {
                if let Some(ref mut sp) = current {
                    if let Some(&(px, py)) = sp.points.last() {
                        let sa_rad = start_a.to_radians();
                        let cx = px - rx * sa_rad.cos();
                        let cy = py - ry * sa_rad.sin();
                        let steps = 24usize;
                        for k in 1..=steps {
                            let t = k as f32 / steps as f32;
                            let ang = (start_a + (end_a - start_a) * t).to_radians();
                            sp.points.push((cx + rx * ang.cos(), cy + ry * ang.sin()));
                        }
                    }
                }
                cur = next;
                continue;
            }
            cur = after_arc;
        } else if let Some(after_rect) = cur.strip_prefix("rectangle") {
            let t = after_rect.trim_start();
            if let Some((coord_s, next)) = take_balanced_parens(t) {
                if let (Some((x1, y1)), Some((x2, y2))) = (
                    current.as_ref().and_then(|sp| sp.points.last().copied()),
                    parse_coord_or_node(&coord_s, nodes, x_unit_pt, y_unit_pt),
                ) {
                    subpaths.push(TikzSubpath {
                        points: vec![(x1, y1), (x2, y1), (x2, y2), (x1, y2)],
                        closed: true,
                    });
                    current = None;
                }
                cur = next;
                continue;
            }
            cur = t;
        } else if let Some(after_circ) = cur.strip_prefix("circle") {
            let t = after_circ.trim_start();
            let mut radius_opt: Option<(f32, &str)> = None;
            if t.starts_with('[') {
                let (opts, next) = take_balanced_brackets(t);
                if let Some(r) = extract_kv_len_pt(&opts, "radius=") {
                    radius_opt = Some((r, next));
                }
            } else if let Some((inner, next)) = take_balanced_parens(t) {
                if let Some(r) = parse_len_pt(&inner, x_unit_pt) {
                    radius_opt = Some((r, next));
                }
            }
            if let Some((r, next)) = radius_opt {
                if let Some((cx, cy)) = current.as_ref().and_then(|sp| sp.points.last().copied()) {
                    let steps = 40usize;
                    let mut pts = Vec::with_capacity(steps);
                    for k in 0..steps {
                        let a = (k as f32 / steps as f32) * std::f32::consts::TAU;
                        pts.push((cx + r * a.cos(), cy + r * (y_unit_pt / x_unit_pt) * a.sin()));
                    }
                    subpaths.push(TikzSubpath {
                        points: pts,
                        closed: true,
                    });
                    current = None;
                }
                cur = next;
                continue;
            }
            cur = t;
        } else if let Some(after_plot) = cur.strip_prefix("plot coordinates") {
            if let Some((inner, next)) = take_balanced_braces(after_plot.trim_start()) {
                let mut pts = Vec::new();
                let mut scan = inner.as_str();
                while let Some(p1) = scan.find('(') {
                    if let Some((coord_s, after)) = take_balanced_parens(&scan[p1..]) {
                        if let Some(pt) = parse_coord_or_node(&coord_s, nodes, x_unit_pt, y_unit_pt)
                        {
                            pts.push(pt);
                        }
                        scan = after;
                    } else {
                        break;
                    }
                }
                if !pts.is_empty() {
                    subpaths.push(TikzSubpath {
                        points: pts,
                        closed: false,
                    });
                }
                cur = next;
                continue;
            }
            cur = after_plot.trim_start();
        } else if cur.starts_with("cycle") {
            if let Some(ref mut sp) = current {
                sp.closed = true;
            }
            cur = cur["cycle".len()..].trim_start();
        } else if cur.starts_with('(') {
            if let Some((coord_s, next)) = take_balanced_parens(cur) {
                if let Some(pt) = parse_coord_or_node(&coord_s, nodes, x_unit_pt, y_unit_pt) {
                    if let Some(prev) = current.take() {
                        if !prev.points.is_empty() {
                            subpaths.push(prev);
                        }
                    }
                    current = Some(TikzSubpath {
                        points: vec![pt],
                        closed: false,
                    });
                }
                cur = next;
                continue;
            }
            break;
        } else {
            // Skip unknown token up to next whitespace or delimiter
            let skip = cur
                .find(|c: char| c.is_whitespace() || c == '(' || c == '-' || c == '.')
                .filter(|&n| n > 0)
                .unwrap_or_else(|| cur.chars().next().map(|c| c.len_utf8()).unwrap_or(cur.len()));
            cur = cur[skip..].trim_start();
        }
    }

    if let Some(sp) = current {
        if !sp.points.is_empty() {
            subpaths.push(sp);
        }
    }
    subpaths
}

fn parse_coord_or_node(
    inner: &str,
    nodes: &HashMap<String, NodeBox>,
    x_unit_pt: f32,
    y_unit_pt: f32,
) -> Option<(f32, f32)> {
    let t = inner.trim();
    if let Some((xs, ys)) = t.split_once(',') {
        let x = parse_len_pt(xs.trim(), x_unit_pt)?;
        let y = parse_len_pt(ys.trim(), y_unit_pt)?;
        return Some((x, y));
    }
    if let Some((name, anchor)) = t.split_once('.') {
        if let Some(nbox) = nodes.get(name.trim()) {
            return Some(nbox.anchor_point(anchor));
        }
    }
    if let Some(nbox) = nodes.get(t) {
        return Some(nbox.anchor_point("center"));
    }
    None
}

fn parse_len_pt(s: &str, default_unit_pt: f32) -> Option<f32> {
    let t = s.trim();
    if let Some(v) = t.strip_suffix("cm") {
        return v.trim().parse::<f32>().ok().map(|n| n * PT_PER_CM);
    }
    if let Some(v) = t.strip_suffix("mm") {
        return v.trim().parse::<f32>().ok().map(|n| n * PT_PER_MM);
    }
    if let Some(v) = t.strip_suffix("pt") {
        return v.trim().parse::<f32>().ok();
    }
    if let Some(v) = t.strip_suffix("in") {
        return v.trim().parse::<f32>().ok().map(|n| n * PT_PER_IN);
    }
    if let Some(v) = t.strip_suffix("em") {
        return v.trim().parse::<f32>().ok().map(|n| n * 10.0);
    }
    t.parse::<f32>().ok().map(|n| n * default_unit_pt)
}

fn extract_kv_len_pt(s: &str, key_eq: &str) -> Option<f32> {
    let idx = s.find(key_eq)?;
    let after = &s[idx + key_eq.len()..];
    let end = after.find(|c: char| c == ',' || c == ']' || c == '}').unwrap_or(after.len());
    parse_len_pt(&after[..end], 1.0)
}

fn parse_color_name(s: &str) -> Option<DrawColor> {
    match s.trim().to_ascii_lowercase().as_str() {
        "black" => Some(DrawColor::Black),
        "white" => Some(DrawColor::White),
        "blue" => Some(DrawColor::Blue),
        "red" => Some(DrawColor::Red),
        "teal" | "green" => Some(DrawColor::Green),
        "orange" => Some(DrawColor::Orange),
        "violet" | "purple" => Some(DrawColor::Purple),
        "gray" | "grey" => Some(DrawColor::Gray),
        _ => None,
    }
}

fn clean_node_text(raw: &str) -> String {
    raw.trim()
        .replace("\\%", "%")
        .replace("\\&", "&")
        .replace("\\_", "_")
        .replace('~', " ")
}

fn estimate_tikz_text_w(text: &str, size_pt: f32) -> f32 {
    let mut w = 0.0_f32;
    for ch in text.chars() {
        w += match ch {
            'i' | 'l' | '1' | '.' | ',' | '-' => 0.34,
            ' ' => 0.28,
            'M' | 'W' => 0.80,
            c if c.is_uppercase() => 0.64,
            _ => 0.54,
        };
    }
    (w * size_pt).max(size_pt * 0.5)
}

fn sanitize_ascii(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii() && !c.is_control() { c } else { ' ' })
        .collect()
}

/// Generates scanline-clipped hatch segments inside an arbitrary (possibly concave) polygon.
fn generate_hatch_lines(
    poly: &[(f32, f32)],
    angle_deg: f32,
    spacing_pt: f32,
) -> Vec<((f32, f32), (f32, f32))> {
    if poly.len() < 3 || spacing_pt <= 0.5 {
        return Vec::new();
    }
    let rad = angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();

    // Rotate polygon by -angle so hatch lines are horizontal (constant y')
    let rot: Vec<(f32, f32)> = poly
        .iter()
        .map(|&(x, y)| (x * cos_a + y * sin_a, -x * sin_a + y * cos_a))
        .collect();

    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(_, ry) in &rot {
        min_y = min_y.min(ry);
        max_y = max_y.max(ry);
    }

    let mut out = Vec::new();
    let n = rot.len();
    let start_k = (min_y / spacing_pt).floor() as i32;
    let end_k = (max_y / spacing_pt).ceil() as i32;

    for k in start_k..=end_k {
        let y_scan = k as f32 * spacing_pt + 0.001;
        let mut xs: Vec<f32> = Vec::new();

        for i in 0..n {
            let (x1, y1) = rot[i];
            let (x2, y2) = rot[(i + 1) % n];
            if (y1 <= y_scan && y2 > y_scan) || (y2 <= y_scan && y1 > y_scan) {
                let t = (y_scan - y1) / (y2 - y1);
                xs.push(x1 + t * (x2 - x1));
            }
        }

        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let mut pair = 0;
        while pair + 1 < xs.len() {
            let rx1 = xs[pair];
            let rx2 = xs[pair + 1];
            if (rx2 - rx1).abs() > 0.35 {
                // Rotate back by +angle
                let p1 = (rx1 * cos_a - y_scan * sin_a, rx1 * sin_a + y_scan * cos_a);
                let p2 = (rx2 * cos_a - y_scan * sin_a, rx2 * sin_a + y_scan * cos_a);
                out.push((p1, p2));
            }
            pair += 2;
        }
    }

    out
}

/// Splits a polyline into dashed sub-polylines matching `dash_pattern` (`[on, off, on, off, ...]`).
fn apply_dash_pattern(points: &[(f32, f32)], pattern: &[f32]) -> Vec<Vec<(f32, f32)>> {
    if points.len() < 2 || pattern.is_empty() {
        return vec![points.to_vec()];
    }
    let mut result: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut current_dash: Vec<(f32, f32)> = Vec::new();

    let mut pat_idx = 0usize;
    let mut pat_rem = pattern[0].max(0.5);
    let mut drawing = true;

    for seg in points.windows(2) {
        let mut p0 = seg[0];
        let p1 = seg[1];
        let mut seg_dx = p1.0 - p0.0;
        let mut seg_dy = p1.1 - p0.1;
        let mut seg_len = (seg_dx * seg_dx + seg_dy * seg_dy).sqrt();

        while seg_len > 1e-4 {
            if drawing && current_dash.is_empty() {
                current_dash.push(p0);
            }
            if seg_len <= pat_rem {
                if drawing {
                    current_dash.push(p1);
                }
                pat_rem -= seg_len;
                seg_len = 0.0;
            } else {
                let frac = pat_rem / seg_len;
                let mid = (p0.0 + seg_dx * frac, p0.1 + seg_dy * frac);
                if drawing {
                    current_dash.push(mid);
                    if current_dash.len() >= 2 {
                        result.push(std::mem::take(&mut current_dash));
                    } else {
                        current_dash.clear();
                    }
                }
                p0 = mid;
                seg_dx = p1.0 - p0.0;
                seg_dy = p1.1 - p0.1;
                seg_len = (seg_dx * seg_dx + seg_dy * seg_dy).sqrt();

                pat_idx = (pat_idx + 1) % pattern.len();
                pat_rem = pattern[pat_idx].max(0.5);
                drawing = pat_idx % 2 == 0;
            }
        }
    }

    if current_dash.len() >= 2 {
        result.push(current_dash);
    }
    result
}

fn build_arrow_polygon(
    pts: &[(f32, f32)],
    at_end: bool,
    length: f32,
    width: f32,
) -> Option<Vec<(f32, f32)>> {
    if pts.len() < 2 {
        return None;
    }
    let (tip, prev) = if at_end {
        let tip = *pts.last()?;
        let prev = pts
            .iter()
            .rev()
            .skip(1)
            .find(|&&(x, y)| (x - tip.0).hypot(y - tip.1) > 0.5)
            .copied()?;
        (tip, prev)
    } else {
        let tip = *pts.first()?;
        let prev = pts
            .iter()
            .skip(1)
            .find(|&&(x, y)| (x - tip.0).hypot(y - tip.1) > 0.5)
            .copied()?;
        (tip, prev)
    };

    let dx = tip.0 - prev.0;
    let dy = tip.1 - prev.1;
    let len = dx.hypot(dy);
    if len < 1e-3 {
        return None;
    }
    let ux = dx / len;
    let uy = dy / len;
    let px = -uy;
    let py = ux;
    let hw = width * 0.5;
    let notch = length * 0.78;
    Some(vec![
        tip,
        (tip.0 - ux * length + px * hw, tip.1 - uy * length + py * hw),
        (tip.0 - ux * notch, tip.1 - uy * notch),
        (tip.0 - ux * length - px * hw, tip.1 - uy * length - py * hw),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_patent_tikz_with_def_foreach_arcs_patterns_and_anchors() {
        let src = r##"\begin{tikzpicture}[
  x=1.25cm, y=1.25cm,
  lbl/.style={font=\sffamily\footnotesize, inner sep=2pt, color=black},
  leader/.style={line width=0.55pt, color=black},
  outline/.style={line width=1.35pt, line join=miter, color=black},
  mainhatch/.style={pattern={Lines[angle=58, distance=6.2pt, line width=0.5pt]}, pattern color=black},
  striphatch/.style={pattern={Lines[angle=-50, distance=3.2pt, line width=1.1pt]}, pattern color=black}
]
\def\leftprofile{%
  (-5.37, 0.00) -- (-5.37, 1.1512) -- (-2.07, 1.9432) -- (-2.07, 2.45) --
  (-1.28, 2.45) -- (-1.28, 1.3728) -- (-4.3950, 0.6252)
  arc [start angle=103.5043, end angle=180, radius=0.15] --
  (-4.51, 0.00) -- cycle
}
\fill[mainhatch] \leftprofile;
\draw[outline] \leftprofile;
\foreach \xA/\yA/\xB/\yB in {
  -5.50/0.00/-5.37/1.1512,
  5.37/0.00/5.50/1.1512%
}{
  \fill[white] (\xA,\yA) rectangle (\xB,\yB);
  \fill[striphatch] (\xA,\yA) rectangle (\xB,\yB);
  \draw[outline] (\xA,\yA) rectangle (\xB,\yB);
}
\draw[line width=0.85pt, dash pattern=on 11pt off 3.5pt on 1.5pt off 3.5pt] (0, 2.86) -- (0, -0.42);
\node[lbl] (lbl300) at (-5.78, 3.72) {300};
\draw[leader, -{Stealth[length=5pt, width=3.5pt]}]
  (lbl300.east) .. controls (-5.18, 3.72) and (-5.05, 3.60) .. (-4.96, 3.42);
\node[font=\sffamily\Large, color=black] at (0, -2.30) {FIG. 3};
\end{tikzpicture}"##;

        assert!(is_advanced_tikz(src));
        let (elems, w, h) = compile_tikz(src, 40.0, 40.0, 460.0, 600.0);
        assert!(w > 100.0 && h > 100.0);
        // Must have hatch lines, white fill polygons, stroked polylines, arrow polygon, and text nodes
        assert!(elems.iter().any(|e| matches!(e, LayoutElement::Line { .. })));
        assert!(elems.iter().any(|e| matches!(e, LayoutElement::Polygon { fill: true, color: DrawColor::White, .. })));
        assert!(elems.iter().any(|e| matches!(e, LayoutElement::Polyline { .. })));
        assert!(elems.iter().any(|e| matches!(e, LayoutElement::Text(r) if r.text == "FIG. 3")));
        assert!(elems.iter().any(|e| matches!(e, LayoutElement::Text(r) if r.text == "300")));
    }
}
