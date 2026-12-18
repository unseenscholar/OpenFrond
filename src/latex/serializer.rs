use crate::latex::ast::{BlockNode, ChartKind, DrawColor, DrawShape, LatexDocument};

pub fn serialize_latex(doc: &LatexDocument) -> String {
    let mut out = String::new();

    let has_drawing = doc
        .blocks
        .iter()
        .any(|b| matches!(b, BlockNode::Drawing { .. }));
    let has_chart = doc
        .blocks
        .iter()
        .any(|b| matches!(b, BlockNode::Chart { .. }));

    if !doc.preamble.trim().is_empty() {
        out.push_str(doc.preamble.trim_end());
        out.push('\n');
        if (has_drawing || has_chart)
            && !doc.preamble.contains("\\usepackage{tikz}")
            && !doc.preamble.contains("standalone")
        {
            out.push_str("\\usepackage{tikz}\n");
        }
        if has_chart && !doc.preamble.contains("\\usepackage{pgfplots}") {
            out.push_str("\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}\n");
        }
    } else {
        out.push_str("\\documentclass[11pt,a4paper]{article}\n");
        if has_drawing || has_chart {
            out.push_str("\\usepackage{tikz}\n");
        }
        if has_chart {
            out.push_str("\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}\n");
        }
    }

    let mut custom_colors: Vec<(u8, u8, u8)> = Vec::new();
    for b in &doc.blocks {
        match b {
            BlockNode::Drawing { shapes, .. } => {
                for s in shapes {
                    if let DrawColor::Custom(r, g, b) = s.color() {
                        if !custom_colors.contains(&(r, g, b)) {
                            custom_colors.push((r, g, b));
                        }
                    }
                }
            }
            BlockNode::Chart { series, .. } => {
                for ser in series {
                    if let DrawColor::Custom(r, g, b) = ser.color {
                        if !custom_colors.contains(&(r, g, b)) {
                            custom_colors.push((r, g, b));
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !custom_colors.is_empty() {
        if !out.contains("\\usepackage{xcolor}") {
            out.push_str("\\usepackage{xcolor}\n");
        }
        for (r, g, b) in custom_colors {
            out.push_str(&format!(
                "\\definecolor{{c{:02X}{:02X}{:02X}}}{{HTML}}{{{:02X}{:02X}{:02X}}}\n",
                r, g, b, r, g, b
            ));
        }
    }

    if let Some(ref title) = doc.metadata.title {
        if !title.is_empty() {
            out.push_str(&format!("\\title{{{}}}\n", title));
        }
    }
    if let Some(ref author) = doc.metadata.author {
        if !author.is_empty() {
            out.push_str(&format!("\\author{{{}}}\n", author));
        }
    }
    if let Some(ref date) = doc.metadata.date {
        if !date.is_empty() {
            out.push_str(&format!("\\date{{{}}}\n", date));
        }
    }

    out.push_str("\n\\begin{document}\n");
    if doc.metadata.has_maketitle {
        out.push_str("\\maketitle\n\n");
    }

    for (idx, block) in doc.blocks.iter().enumerate() {
        if idx > 0 {
            out.push('\n');
        }
        match block {
            BlockNode::Heading {
                level,
                numbered,
                text,
                label,
            } => {
                out.push_str(&format!("{}{{{}}}\n", level.command(*numbered), text));
                if !label.trim().is_empty() {
                    out.push_str(&format!("\\label{{{}}}\n", label.trim()));
                }
            }
            BlockNode::Paragraph { text } => {
                out.push_str(text.trim());
                out.push('\n');
            }
            BlockNode::DisplayMath {
                latex,
                numbered,
                label,
            } => {
                if *numbered {
                    out.push_str("\\begin{equation}\n");
                    if !label.trim().is_empty() {
                        out.push_str(&format!("\\label{{{}}}\n", label.trim()));
                    }
                    out.push_str(latex.trim());
                    out.push_str("\n\\end{equation}\n");
                } else {
                    out.push_str("\\[\n");
                    out.push_str(latex.trim());
                    out.push_str("\n\\]\n");
                }
            }
            BlockNode::List { ordered, items } => {
                let env = if *ordered { "enumerate" } else { "itemize" };
                out.push_str(&format!("\\begin{{{}}}\n", env));
                for item in items {
                    out.push_str(&format!("    \\item {}\n", item.trim()));
                }
                out.push_str(&format!("\\end{{{}}}\n", env));
            }
            BlockNode::Figure {
                path,
                caption,
                label,
                width,
            } => {
                out.push_str("\\begin{figure}[htbp]\n");
                out.push_str("    \\centering\n");
                out.push_str(&format!(
                    "    \\includegraphics[width={}]{{{}}}\n",
                    width, path
                ));
                if !caption.trim().is_empty() {
                    out.push_str(&format!("    \\caption{{{}}}\n", caption.trim()));
                }
                if !label.trim().is_empty() {
                    out.push_str(&format!("    \\label{{{}}}\n", label.trim()));
                }
                out.push_str("\\end{figure}\n");
            }
            BlockNode::Drawing {
                caption,
                label,
                canvas_w,
                canvas_h,
                shapes,
                raw_tikz,
            } => {
                if let Some(raw) = raw_tikz {
                    if caption.trim().is_empty() && label.trim().is_empty() {
                        out.push_str(raw.trim());
                        out.push('\n');
                    } else {
                        out.push_str("\\begin{figure}[htbp]\n");
                        out.push_str("    \\centering\n");
                        out.push_str(raw.trim());
                        out.push('\n');
                        if !caption.trim().is_empty() {
                            out.push_str(&format!("    \\caption{{{}}}\n", caption.trim()));
                        }
                        if !label.trim().is_empty() {
                            out.push_str(&format!("    \\label{{{}}}\n", label.trim()));
                        }
                        out.push_str("\\end{figure}\n");
                    }
                    continue;
                }
                out.push_str("\\begin{figure}[htbp]\n");
                out.push_str("    \\centering\n");
                out.push_str(&format!(
                    "    % openfrond-canvas: {:.1}x{:.1}\n",
                    canvas_w, canvas_h
                ));
                out.push_str("    \\begin{tikzpicture}[thick]\n");
                for shape in shapes {
                    match shape {
                        DrawShape::Rect {
                            x1,
                            y1,
                            x2,
                            y2,
                            color,
                            label: lbl,
                        } => {
                            let ty1 = canvas_h - y1;
                            let ty2 = canvas_h - y2;
                            out.push_str(&format!(
                                "        \\draw[{}] ({:.2},{:.2}) rectangle ({:.2},{:.2});\n",
                                color.tikz_color_expr(),
                                x1,
                                ty1,
                                x2,
                                ty2
                            ));
                            if !lbl.trim().is_empty() {
                                out.push_str(&format!(
                                    "        \\node[{}] at ({:.2},{:.2}) {{{}}};\n",
                                    color.tikz_color_expr(),
                                    (x1 + x2) * 0.5,
                                    (ty1 + ty2) * 0.5,
                                    lbl.trim()
                                ));
                            }
                        }
                        DrawShape::Circle {
                            cx,
                            cy,
                            r,
                            color,
                            label: lbl,
                        } => {
                            let tcy = canvas_h - cy;
                            out.push_str(&format!(
                                "        \\draw[{}] ({:.2},{:.2}) circle ({:.2});\n",
                                color.tikz_color_expr(),
                                cx,
                                tcy,
                                r
                            ));
                            if !lbl.trim().is_empty() {
                                out.push_str(&format!(
                                    "        \\node[{}] at ({:.2},{:.2}) {{{}}};\n",
                                    color.tikz_color_expr(),
                                    cx,
                                    tcy,
                                    lbl.trim()
                                ));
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
                            let ty1 = canvas_h - y1;
                            let ty2 = canvas_h - y2;
                            let opts = if *arrow {
                                format!("->,{}", color.tikz_color_expr())
                            } else {
                                color.tikz_color_expr().to_string()
                            };
                            out.push_str(&format!(
                                "        \\draw[{}] ({:.2},{:.2}) -- ({:.2},{:.2});\n",
                                opts, x1, ty1, x2, ty2
                            ));
                        }
                        DrawShape::Freehand {
                            points,
                            color,
                            stroke_width,
                        } => {
                            if points.len() >= 2 {
                                let coords: Vec<String> = points
                                    .iter()
                                    .map(|(x, y)| format!("({:.2},{:.2})", x, canvas_h - y))
                                    .collect();
                                out.push_str(&format!(
                                    "        \\draw[smooth,{},line width={:.1}pt] plot coordinates {{ {} }};\n",
                                    color.tikz_color_expr(),
                                    stroke_width,
                                    coords.join(" ")
                                ));
                            }
                        }
                        DrawShape::Label { x, y, text, color } => {
                            let ty = canvas_h - y;
                            out.push_str(&format!(
                                "        \\node[{}] at ({:.2},{:.2}) {{{}}};\n",
                                color.tikz_color_expr(),
                                x,
                                ty,
                                text.trim()
                            ));
                        }
                    }
                }
                out.push_str("    \\end{tikzpicture}\n");
                if !caption.trim().is_empty() {
                    out.push_str(&format!("    \\caption{{{}}}\n", caption.trim()));
                }
                if !label.trim().is_empty() {
                    out.push_str(&format!("    \\label{{{}}}\n", label.trim()));
                }
                out.push_str("\\end{figure}\n");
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
                out.push_str("\\begin{figure}[htbp]\n");
                out.push_str("    \\centering\n");
                out.push_str("    \\begin{tikzpicture}\n");
                let mut axis_opts = vec![
                    format!("title={{{}}}", title.trim()),
                    format!("xlabel={{{}}}", x_label.trim()),
                    format!("ylabel={{{}}}", y_label.trim()),
                ];
                if *show_grid {
                    axis_opts.push("grid=major".to_string());
                }
                if *kind == ChartKind::Bar {
                    axis_opts.push("ybar".to_string());
                }
                out.push_str(&format!(
                    "        \\begin{{axis}}[{}]\n",
                    axis_opts.join(", ")
                ));
                for s in series {
                    let plot_opts = match kind {
                        ChartKind::Line => format!("color={},mark=*", s.color.tikz_color_expr()),
                        ChartKind::Bar => format!("fill={}", s.color.tikz_color_expr()),
                        ChartKind::Scatter => {
                            format!("only marks,color={},mark=*", s.color.tikz_color_expr())
                        }
                    };
                    let coords: Vec<String> = s
                        .points
                        .iter()
                        .map(|(x, y)| format!("({:.2},{:.2})", x, y))
                        .collect();
                    out.push_str(&format!(
                        "            \\addplot[{}] coordinates {{ {} }};\n",
                        plot_opts,
                        coords.join(" ")
                    ));
                    if !s.name.trim().is_empty() {
                        out.push_str(&format!(
                            "            \\addlegendentry{{{}}}\n",
                            s.name.trim()
                        ));
                    }
                }
                out.push_str("        \\end{axis}\n");
                out.push_str("    \\end{tikzpicture}\n");
                if !caption.trim().is_empty() {
                    out.push_str(&format!("    \\caption{{{}}}\n", caption.trim()));
                }
                if !label.trim().is_empty() {
                    out.push_str(&format!("    \\label{{{}}}\n", label.trim()));
                }
                out.push_str("\\end{figure}\n");
            }
            BlockNode::Table {
                caption,
                label,
                headers,
                rows,
            } => {
                let cols = headers.len().max(1);
                let col_spec = "l".repeat(cols);
                out.push_str("\\begin{table}[htbp]\n");
                out.push_str("    \\centering\n");
                if !caption.trim().is_empty() {
                    out.push_str(&format!("    \\caption{{{}}}\n", caption.trim()));
                }
                if !label.trim().is_empty() {
                    out.push_str(&format!("    \\label{{{}}}\n", label.trim()));
                }
                out.push_str(&format!("    \\begin{{tabular}}{{{}}}\n", col_spec));
                out.push_str("        \\hline\n");
                out.push_str(&format!("        {} \\\\\n", headers.join(" & ")));
                out.push_str("        \\hline\n");
                for row in rows {
                    out.push_str(&format!("        {} \\\\\n", row.join(" & ")));
                }
                out.push_str("        \\hline\n");
                out.push_str("    \\end{tabular}\n");
                out.push_str("\\end{table}\n");
            }
            BlockNode::RawLatex { code } => {
                out.push_str(code.trim_end());
                out.push('\n');
            }
        }
    }

    out.push_str("\n\\end{document}\n");
    out
}
