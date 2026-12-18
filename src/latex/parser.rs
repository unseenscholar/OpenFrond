use crate::latex::tikz::is_advanced_tikz;
use crate::latex::ast::{
    BlockNode, ChartKind, ChartSeries, DocumentMetadata, DrawColor, DrawShape, HeadingLevel,
    LatexDocument,
};

pub fn parse_latex(input: &str) -> LatexDocument {
    let normalized = input.replace("\r\n", "\n");
    let begin_marker = "\\begin{document}";
    let end_marker = "\\end{document}";

    let (raw_preamble, body) = match normalized.find(begin_marker) {
        Some(begin_idx) => {
            let pre = &normalized[..begin_idx];
            let after_begin = &normalized[begin_idx + begin_marker.len()..];
            let body_slice = match after_begin.find(end_marker) {
                Some(end_idx) => &after_begin[..end_idx],
                None => after_begin,
            };
            (pre.to_string(), body_slice)
        }
        None => (
            "\\documentclass[11pt]{article}\n\\usepackage{amsmath,amssymb}\n".to_string(),
            normalized.as_str(),
        ),
    };

    let (preamble, mut metadata) = extract_preamble_metadata(&raw_preamble);
    let expanded_body = expand_preamble_newcommands(&raw_preamble, body);
    let blocks = parse_body(&expanded_body, &mut metadata);

    LatexDocument {
        preamble,
        metadata,
        blocks,
    }
}

fn expand_preamble_newcommands(preamble: &str, body: &str) -> String {
    let mut zero_arg: Vec<(String, String)> = Vec::new();
    let mut one_arg: Vec<(String, String)> = Vec::new();

    for line in preamble.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("\\newcommand") else {
            continue;
        };
        let rest = rest.trim_start();
        let (cmd, after_cmd) = if let Some(r) = rest.strip_prefix('{') {
            if let Some(end) = r.find('}') {
                (r[..end].trim().to_string(), r[end + 1..].trim_start())
            } else {
                continue;
            }
        } else {
            continue;
        };
        if !cmd.starts_with('\\') || cmd.len() < 2 {
            continue;
        }
        let (nargs, after_n) = if let Some(r) = after_cmd.strip_prefix("[1]") {
            (1usize, r.trim_start())
        } else if let Some(r) = after_cmd.strip_prefix("[0]") {
            (0usize, r.trim_start())
        } else {
            (0usize, after_cmd)
        };
        if let Some(def) = extract_single_brace_cmd(after_n, "") {
            if nargs == 0 {
                zero_arg.push((cmd, def));
            } else if nargs == 1 {
                one_arg.push((cmd, def));
            }
        }
    }

    if zero_arg.is_empty() && one_arg.is_empty() {
        return body.to_string();
    }

    let mut out = body.to_string();
    zero_arg.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    for (cmd, def) in &zero_arg {
        let mut next = String::with_capacity(out.len());
        let mut scan = out.as_str();
        while let Some(pos) = scan.find(cmd.as_str()) {
            next.push_str(&scan[..pos]);
            let after = &scan[pos + cmd.len()..];
            let ok = after.chars().next().map(|c| !c.is_ascii_alphabetic()).unwrap_or(true);
            if ok {
                next.push_str(def);
            } else {
                next.push_str(cmd);
            }
            scan = after;
        }
        next.push_str(scan);
        out = next;
    }
    for (cmd, def) in &one_arg {
        let pat = format!("{}{{", cmd);
        let mut next = String::with_capacity(out.len());
        let mut scan = out.as_str();
        while let Some(pos) = scan.find(pat.as_str()) {
            next.push_str(&scan[..pos]);
            let after = &scan[pos + pat.len()..];
            if let Some(end) = after.find('}') {
                let arg = &after[..end];
                next.push_str(&def.replace("#1", arg));
                scan = &after[end + 1..];
            } else {
                next.push_str(&pat);
                scan = after;
            }
        }
        next.push_str(scan);
        out = next;
    }
    out
}

fn extract_preamble_metadata(raw_preamble: &str) -> (String, DocumentMetadata) {
    let mut meta = DocumentMetadata::default();
    let mut kept_lines = Vec::new();

    for line in raw_preamble.lines() {
        let trimmed = line.trim();
        if let Some(arg) = extract_single_brace_cmd(trimmed, "\\title") {
            meta.title = Some(arg);
        } else if let Some(arg) = extract_single_brace_cmd(trimmed, "\\author") {
            meta.author = Some(arg);
        } else if let Some(arg) = extract_single_brace_cmd(trimmed, "\\date") {
            meta.date = Some(arg);
        } else {
            kept_lines.push(line);
        }
    }

    let mut clean_preamble = kept_lines.join("\n").trim_end().to_string();
    if !clean_preamble.is_empty() {
        clean_preamble.push('\n');
    }
    (clean_preamble, meta)
}

fn parse_body(body: &str, meta: &mut DocumentMetadata) -> Vec<BlockNode> {
    let lines: Vec<&str> = body.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let trimmed = lines[i].trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if trimmed == "\\maketitle" {
            meta.has_maketitle = true;
            i += 1;
            continue;
        }

        if let Some((level, numbered, text)) = parse_heading_line(trimmed) {
            let mut label = String::new();
            if i + 1 < lines.len() {
                if let Some(l) = extract_single_brace_cmd(lines[i + 1].trim(), "\\label") {
                    label = l;
                    i += 1;
                }
            }
            blocks.push(BlockNode::Heading {
                level,
                numbered,
                text,
                label,
            });
            i += 1;
            continue;
        }

        if trimmed.starts_with("\\[") {
            let mut math_lines = Vec::new();
            let first = trimmed.trim_start_matches("\\[").trim();
            if let Some(inline_end) = first.strip_suffix("\\]") {
                blocks.push(BlockNode::DisplayMath {
                    latex: inline_end.trim().to_string(),
                    numbered: false,
                    label: String::new(),
                });
                i += 1;
                continue;
            }
            if !first.is_empty() {
                math_lines.push(first.to_string());
            }
            i += 1;
            while i < lines.len() {
                let l = lines[i].trim();
                if let Some(before_end) = l.strip_suffix("\\]") {
                    if !before_end.trim().is_empty() {
                        math_lines.push(before_end.trim().to_string());
                    }
                    i += 1;
                    break;
                }
                math_lines.push(l.to_string());
                i += 1;
            }
            blocks.push(BlockNode::DisplayMath {
                latex: math_lines.join("\n"),
                numbered: false,
                label: String::new(),
            });
            continue;
        }

        if let Some(env_name) = extract_begin_env(trimmed) {
            let end_tag = format!("\\end{{{}}}", env_name);
            let start_idx = i;
            i += 1;
            let mut inner = Vec::new();
            while i < lines.len() {
                if lines[i].trim().starts_with(&end_tag) {
                    i += 1;
                    break;
                }
                inner.push(lines[i]);
                i += 1;
            }

            match env_name.as_str() {
                "equation" | "equation*" => {
                    let mut label = String::new();
                    let mut math_body = Vec::new();
                    for &l in &inner {
                        if let Some(lbl) = extract_single_brace_cmd(l.trim(), "\\label") {
                            label = lbl;
                        } else {
                            math_body.push(l);
                        }
                    }
                    blocks.push(BlockNode::DisplayMath {
                        latex: math_body.join("\n").trim().to_string(),
                        numbered: env_name == "equation",
                        label,
                    });
                }
                "itemize" | "enumerate" => {
                    let items = parse_list_items(&inner);
                    blocks.push(BlockNode::List {
                        ordered: env_name == "enumerate",
                        items,
                    });
                }
                "figure" => {
                    if let Some(chart) = parse_pgfplots_figure_env(&inner) {
                        blocks.push(chart);
                    } else if let Some(drawing) = parse_tikz_figure_env(&inner) {
                        blocks.push(drawing);
                    } else if let Some(fig) = parse_figure_env(&inner) {
                        blocks.push(fig);
                    } else {
                        blocks.push(BlockNode::RawLatex {
                            code: lines[start_idx..i].join("\n"),
                        });
                    }
                }
                "tikzpicture" => {
                    let full_block = lines[start_idx..i].join("\n");
                    if is_advanced_tikz(&full_block) {
                        blocks.push(BlockNode::Drawing {
                            caption: String::new(),
                            label: String::new(),
                            canvas_w: 10.0,
                            canvas_h: 5.0,
                            shapes: Vec::new(),
                            raw_tikz: Some(full_block),
                        });
                    } else {
                        blocks.push(parse_tikz_commands(
                            &inner,
                            10.0,
                            5.0,
                            String::new(),
                            String::new(),
                        ));
                    }
                }
                "table" => {
                    if let Some(tbl) = parse_table_env(&inner) {
                        blocks.push(tbl);
                    } else {
                        blocks.push(BlockNode::RawLatex {
                            code: lines[start_idx..i].join("\n"),
                        });
                    }
                }
                _ => {
                    blocks.push(BlockNode::RawLatex {
                        code: lines[start_idx..i].join("\n"),
                    });
                }
            }
            continue;
        }

        if trimmed.starts_with('%')
            || trimmed.starts_with("\\newpage")
            || trimmed.starts_with("\\tableofcontents")
            || trimmed.starts_with("\\bibliographystyle")
            || trimmed.starts_with("\\bibliography")
        {
            blocks.push(BlockNode::RawLatex {
                code: lines[i].to_string(),
            });
            i += 1;
            continue;
        }

        let mut para_lines = Vec::new();
        while i < lines.len() {
            let l = lines[i].trim();
            if l.is_empty()
                || l == "\\maketitle"
                || parse_heading_line(l).is_some()
                || l.starts_with("\\[")
                || extract_begin_env(l).is_some()
                || l.starts_with('%')
                || l.starts_with("\\newpage")
                || l.starts_with("\\tableofcontents")
            {
                break;
            }
            para_lines.push(l);
            i += 1;
        }
        if !para_lines.is_empty() {
            blocks.push(BlockNode::Paragraph {
                text: para_lines.join(" "),
            });
        }
    }

    blocks
}

fn parse_pgfplots_figure_env(lines: &[&str]) -> Option<BlockNode> {
    if !lines.iter().any(|l| l.contains("\\begin{axis}")) {
        return None;
    }
    let mut title = String::new();
    let mut x_label = "X".to_string();
    let mut y_label = "Y".to_string();
    let mut show_grid = false;
    let mut kind = ChartKind::Line;
    let mut caption = String::new();
    let mut label = String::new();
    let mut series: Vec<ChartSeries> = Vec::new();

    for &raw in lines {
        let trimmed = raw.trim();
        if trimmed.starts_with("\\begin{axis}") {
            let (opts, _) = take_bracket_opts(trimmed.trim_start_matches("\\begin{axis}"));
            if let Some(t) = extract_kv_brace(&opts, "title") {
                title = t;
            }
            if let Some(xl) = extract_kv_brace(&opts, "xlabel") {
                x_label = xl;
            }
            if let Some(yl) = extract_kv_brace(&opts, "ylabel") {
                y_label = yl;
            }
            if opts.contains("grid=") {
                show_grid = true;
            }
            if opts.contains("ybar") {
                kind = ChartKind::Bar;
            }
        } else if let Some(rest) = trimmed.strip_prefix("\\addplot") {
            let (opts, after) = take_bracket_opts(rest);
            if opts.contains("only marks") {
                kind = ChartKind::Scatter;
            }
            let color = extract_plot_color(&opts);
            let points = parse_coord_list(after);
            series.push(ChartSeries {
                name: format!("Series {}", series.len() + 1),
                color,
                points,
            });
        } else if let Some(leg) = extract_single_brace_cmd(trimmed, "\\addlegendentry") {
            if let Some(last) = series.last_mut() {
                last.name = leg;
            }
        } else if let Some(c) = extract_single_brace_cmd(trimmed, "\\caption") {
            caption = c;
        } else if let Some(l) = extract_single_brace_cmd(trimmed, "\\label") {
            label = l;
        }
    }

    if series.is_empty() {
        return None;
    }

    Some(BlockNode::Chart {
        title,
        caption,
        label,
        kind,
        x_label,
        y_label,
        show_grid,
        series,
    })
}

fn extract_kv_brace(opts: &str, key: &str) -> Option<String> {
    let needle = format!("{}=", key);
    let pos = opts.find(&needle)?;
    let rest = opts[pos + needle.len()..].trim_start();
    if let Some(inner) = rest.strip_prefix('{') {
        let end = inner.find('}')?;
        return Some(inner[..end].to_string());
    }
    let end = rest.find(',').unwrap_or(rest.len());
    Some(rest[..end].trim().to_string())
}

fn extract_plot_color(opts: &str) -> DrawColor {
    for part in opts.split(',') {
        let p = part.trim();
        let val = p
            .strip_prefix("color=")
            .or_else(|| p.strip_prefix("fill="))
            .unwrap_or(p);
        if matches!(
            val,
            "black" | "blue" | "red" | "teal" | "green" | "orange" | "violet" | "purple" | "gray"
        ) {
            return DrawColor::from_tikz(val);
        }
    }
    DrawColor::Blue
}

fn parse_coord_list(s: &str) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let mut scan = s;
    while let Some(open) = scan.find('(') {
        let after = &scan[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inner = &after[..close];
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 2 {
            if let (Ok(x), Ok(y)) = (parts[0].trim().parse::<f32>(), parts[1].trim().parse::<f32>()) {
                pts.push((x, y));
            }
        }
        scan = &after[close + 1..];
    }
    pts
}

fn parse_tikz_figure_env(lines: &[&str]) -> Option<BlockNode> {
    let mut has_tikz = false;
    let mut in_tikz = false;
    let mut tikz_lines = Vec::new();
    let mut full_tikz_lines = Vec::new();
    let mut caption = String::new();
    let mut label = String::new();
    let mut canvas_w = 10.0f32;
    let mut canvas_h = 5.0f32;

    for &line in lines {
        let trimmed = line.trim();
        if let Some(dims) = trimmed.strip_prefix("% openfrond-canvas:") {
            let parts: Vec<&str> = dims.trim().split('x').collect();
            if parts.len() == 2 {
                if let (Ok(w), Ok(h)) = (parts[0].parse::<f32>(), parts[1].parse::<f32>()) {
                    canvas_w = w.clamp(4.0, 20.0);
                    canvas_h = h.clamp(2.0, 12.0);
                }
            }
        } else if trimmed.starts_with("\\begin{tikzpicture}") {
            has_tikz = true;
            in_tikz = true;
            full_tikz_lines.push(line);
        } else if trimmed.starts_with("\\end{tikzpicture}") {
            in_tikz = false;
            full_tikz_lines.push(line);
        } else if in_tikz {
            tikz_lines.push(line);
            full_tikz_lines.push(line);
        } else if let Some(c) = extract_single_brace_cmd(trimmed, "\\caption") {
            caption = c;
        } else if let Some(l) = extract_single_brace_cmd(trimmed, "\\label") {
            label = l;
        }
    }

    if !has_tikz {
        return None;
    }

    let full_block = full_tikz_lines.join("\n");
    if is_advanced_tikz(&full_block) {
        return Some(BlockNode::Drawing {
            caption,
            label,
            canvas_w,
            canvas_h,
            shapes: Vec::new(),
            raw_tikz: Some(full_block),
        });
    }
    Some(parse_tikz_commands(
        &tikz_lines,
        canvas_w,
        canvas_h,
        caption,
        label,
    ))
}

fn parse_tikz_commands(
    lines: &[&str],
    canvas_w: f32,
    canvas_h: f32,
    caption: String,
    label: String,
) -> BlockNode {
    let mut shapes = Vec::new();

    for &raw in lines {
        let line = raw.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with('%') {
            continue;
        }

        if let Some(rest) = line.strip_prefix("\\draw") {
            let (opts, after_opts) = take_bracket_opts(rest);
            let arrow = opts.contains("->");
            let color = extract_color_from_opts(&opts);

            if after_opts.contains("plot coordinates") {
                let raw_pts = parse_coord_list(after_opts);
                let flipped: Vec<(f32, f32)> =
                    raw_pts.into_iter().map(|(x, ty)| (x, canvas_h - ty)).collect();
                if flipped.len() >= 2 {
                    shapes.push(DrawShape::Freehand {
                        points: flipped,
                        color,
                        stroke_width: extract_line_width(&opts).unwrap_or(1.6),
                    });
                }
            } else if let Some(rect_pos) = after_opts.find("rectangle") {
                let left = &after_opts[..rect_pos];
                let right = &after_opts[rect_pos + "rectangle".len()..];
                if let (Some((x1, ty1)), Some((x2, ty2))) = (parse_coord(left), parse_coord(right)) {
                    shapes.push(DrawShape::Rect {
                        x1,
                        y1: canvas_h - ty1,
                        x2,
                        y2: canvas_h - ty2,
                        color,
                        label: String::new(),
                    });
                }
            } else if let Some(circ_pos) = after_opts.find("circle") {
                let left = &after_opts[..circ_pos];
                let right = &after_opts[circ_pos + "circle".len()..];
                if let (Some((cx, tcy)), Some(r)) =
                    (parse_coord(left), parse_single_paren_f32(right))
                {
                    shapes.push(DrawShape::Circle {
                        cx,
                        cy: canvas_h - tcy,
                        r,
                        color,
                        label: String::new(),
                    });
                }
            } else if let Some(dash_pos) = after_opts.find("--") {
                let left = &after_opts[..dash_pos];
                let right = &after_opts[dash_pos + 2..];
                if let (Some((x1, ty1)), Some((x2, ty2))) = (parse_coord(left), parse_coord(right)) {
                    shapes.push(DrawShape::Line {
                        x1,
                        y1: canvas_h - ty1,
                        x2,
                        y2: canvas_h - ty2,
                        arrow,
                        color,
                    });
                }
            }
        } else if let Some(rest) = line.strip_prefix("\\node") {
            let (opts, after_opts) = take_bracket_opts(rest);
            let color = extract_color_from_opts(&opts);
            if let Some((x, ty)) = parse_coord(after_opts) {
                if let (Some(b1), Some(b2)) = (after_opts.find('{'), after_opts.rfind('}')) {
                    if b2 > b1 {
                        let text = after_opts[b1 + 1..b2].to_string();
                        shapes.push(DrawShape::Label {
                            x,
                            y: canvas_h - ty,
                            text,
                            color,
                        });
                    }
                }
            }
        }
    }

    BlockNode::Drawing {
        caption,
        label,
        canvas_w,
        canvas_h,
        shapes,
        raw_tikz: None,
    }
}

fn extract_line_width(opts: &str) -> Option<f32> {
    for part in opts.split(',') {
        let p = part.trim();
        if let Some(rest) = p.strip_prefix("line width=") {
            return rest.trim().trim_end_matches("pt").trim().parse::<f32>().ok();
        }
    }
    None
}

fn take_bracket_opts(s: &str) -> (String, &str) {
    let trimmed = s.trim_start();
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            return (rest[..end].to_string(), rest[end + 1..].trim());
        }
    }
    (String::new(), trimmed)
}

fn extract_color_from_opts(opts: &str) -> DrawColor {
    for part in opts.split(',') {
        let p = part.trim();
        if matches!(
            p,
            "black" | "blue" | "red" | "teal" | "green" | "orange" | "violet" | "purple" | "gray" | "grey"
        ) {
            return DrawColor::from_tikz(p);
        }
    }
    DrawColor::Black
}

fn parse_coord(s: &str) -> Option<(f32, f32)> {
    let start = s.find('(')?;
    let end = s[start..].find(')')? + start;
    let inner = &s[start + 1..end];
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 2 {
        return None;
    }
    let x = parts[0].trim().parse::<f32>().ok()?;
    let y = parts[1].trim().parse::<f32>().ok()?;
    Some((x, y))
}

fn parse_single_paren_f32(s: &str) -> Option<f32> {
    let start = s.find('(')?;
    let end = s[start..].find(')')? + start;
    let inner = s[start + 1..end].trim().trim_end_matches("cm").trim();
    inner.parse::<f32>().ok()
}

fn parse_heading_line(line: &str) -> Option<(HeadingLevel, bool, String)> {
    let candidates = [
        ("\\subsubsection*", HeadingLevel::Subsubsection, false),
        ("\\subsubsection", HeadingLevel::Subsubsection, true),
        ("\\subsection*", HeadingLevel::Subsection, false),
        ("\\subsection", HeadingLevel::Subsection, true),
        ("\\section*", HeadingLevel::Section, false),
        ("\\section", HeadingLevel::Section, true),
    ];
    for (cmd, level, numbered) in candidates {
        if let Some(arg) = extract_single_brace_cmd(line, cmd) {
            return Some((level, numbered, arg));
        }
    }
    None
}

fn extract_single_brace_cmd(line: &str, cmd: &str) -> Option<String> {
    let rest = line.strip_prefix(cmd)?;
    let rest = rest.trim_start();
    if !rest.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    let mut end_idx = None;
    for (idx, ch) in rest.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end_idx = Some(idx);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end_idx?;
    let trailing = rest[end + 1..].trim();
    if !trailing.is_empty() && !trailing.starts_with('%') {
        return None;
    }
    Some(rest[1..end].to_string())
}

fn extract_begin_env(line: &str) -> Option<String> {
    let rest = line.strip_prefix("\\begin{")?;
    let end = rest.find('}')?;
    Some(rest[..end].to_string())
}

fn parse_list_items(lines: &[&str]) -> Vec<String> {
    let mut items = Vec::new();
    let mut current: Option<String> = None;

    for line in lines {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\\item") {
            if let Some(prev) = current.take() {
                items.push(prev.trim().to_string());
            }
            current = Some(rest.trim().to_string());
        } else if let Some(ref mut cur) = current {
            if !trimmed.is_empty() {
                if !cur.is_empty() {
                    cur.push(' ');
                }
                cur.push_str(trimmed);
            }
        }
    }
    if let Some(last) = current {
        items.push(last.trim().to_string());
    }
    if items.is_empty() {
        items.push(String::new());
    }
    items
}

fn parse_figure_env(lines: &[&str]) -> Option<BlockNode> {
    let mut path = String::new();
    let mut caption = String::new();
    let mut label = String::new();
    let mut width = "0.8\\linewidth".to_string();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.contains("\\includegraphics") {
            if let Some(opt_start) = trimmed.find('[') {
                if let Some(opt_end) = trimmed[opt_start..].find(']') {
                    let opts = &trimmed[opt_start + 1..opt_start + opt_end];
                    if let Some(w) = opts.strip_prefix("width=") {
                        width = w.trim().to_string();
                    }
                }
            }
            if let Some(b_start) = trimmed.find('{') {
                if let Some(b_end) = trimmed[b_start..].find('}') {
                    path = trimmed[b_start + 1..b_start + b_end].to_string();
                }
            }
        } else if let Some(c) = extract_single_brace_cmd(trimmed, "\\caption") {
            caption = c;
        } else if let Some(l) = extract_single_brace_cmd(trimmed, "\\label") {
            label = l;
        }
    }

    if path.is_empty() {
        return None;
    }

    Some(BlockNode::Figure {
        path,
        caption,
        label,
        width,
    })
}

fn parse_table_env(lines: &[&str]) -> Option<BlockNode> {
    let mut caption = String::new();
    let mut label = String::new();
    let mut in_tabular = false;
    let mut data_rows: Vec<Vec<String>> = Vec::new();

    for line in lines {
        let trimmed = line.trim();
        if let Some(c) = extract_single_brace_cmd(trimmed, "\\caption") {
            caption = c;
        } else if let Some(l) = extract_single_brace_cmd(trimmed, "\\label") {
            label = l;
        } else if trimmed.starts_with("\\begin{tabular}") {
            in_tabular = true;
        } else if trimmed.starts_with("\\end{tabular}") {
            in_tabular = false;
        } else if in_tabular {
            if trimmed.is_empty()
                || trimmed == "\\hline"
                || trimmed == "\\toprule"
                || trimmed == "\\midrule"
                || trimmed == "\\bottomrule"
            {
                continue;
            }
            let cleaned = trimmed.trim_end_matches("\\\\").trim();
            if cleaned.contains('&') {
                let cells: Vec<String> = cleaned
                    .split('&')
                    .map(|c| c.trim().to_string())
                    .collect();
                data_rows.push(cells);
            }
        }
    }

    if data_rows.is_empty() {
        return None;
    }
    let headers = data_rows.remove(0);
    Some(BlockNode::Table {
        caption,
        label,
        headers,
        rows: data_rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::latex::serializer::serialize_latex;

    #[test]
    fn round_trip_freehand_and_chart() {
        let src = r#"\documentclass{article}
\usepackage{tikz}
\usepackage{pgfplots}
\begin{document}
\begin{figure}[htbp]
    \centering
    % openfrond-canvas: 10.0x4.0
    \begin{tikzpicture}[thick]
        \draw[smooth,orange,line width=1.8pt] plot coordinates { (1.00,2.00) (2.50,3.20) (4.00,1.80) };
    \end{tikzpicture}
    \caption{Freehand Sketch}
    \label{fig:sketch}
\end{figure}

\begin{figure}[htbp]
    \centering
    \begin{tikzpicture}
        \begin{axis}[title={Throughput}, xlabel={Threads}, ylabel={Ops/s}, grid=major]
            \addplot[color=blue,mark=*] coordinates { (1.00,10.00) (2.00,19.00) (4.00,36.00) };
            \addlegendentry{OpenFrond}
        \end{axis}
    \end{tikzpicture}
    \caption{Benchmark}
    \label{fig:bench}
\end{figure}
\end{document}
"#;
        let doc = parse_latex(src);
        assert_eq!(doc.blocks.len(), 2);
        assert!(matches!(doc.blocks[0], BlockNode::Drawing { .. }));
        assert!(matches!(doc.blocks[1], BlockNode::Chart { .. }));
        let reserialized = serialize_latex(&doc);
        assert!(reserialized.contains("plot coordinates"));
        assert!(reserialized.contains("\\begin{axis}"));
    }
}
