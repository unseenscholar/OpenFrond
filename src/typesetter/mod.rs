pub mod charts;
pub mod math;
pub mod validator;

use crate::config::PaperSize;
use crate::latex::ast::{BlockNode, DrawColor, DrawShape, HeadingLevel, LatexDocument};
use crate::latex::bibtex::BibEntry;
use crate::typesetter::charts::layout_chart;
use crate::typesetter::math::{format_math_pdf_ascii, format_math_unicode};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FontStyle {
    Regular,
    Bold,
    Italic,
    Monospace,
}

#[derive(Debug, Clone, Serialize)]
pub struct PositionedRun {
    pub x_pt: f32,
    pub y_pt: f32,
    pub size_pt: f32,
    pub style: FontStyle,
    pub color: DrawColor,
    pub text: String,
    pub pdf_text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind")]
pub enum LayoutElement {
    Text(PositionedRun),
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        thickness: f32,
        arrow: bool,
        color: DrawColor,
    },
    Polyline {
        points: Vec<(f32, f32)>,
        thickness: f32,
        color: DrawColor,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        stroke: f32,
        fill: bool,
        color: DrawColor,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        stroke: f32,
        fill: bool,
        color: DrawColor,
    },
    Polygon {
        points: Vec<(f32, f32)>,
        stroke: f32,
        fill: bool,
        color: DrawColor,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct TypesetPage {
    pub page_number: usize,
    pub width_pt: f32,
    pub height_pt: f32,
    pub elements: Vec<LayoutElement>,
}

/// Pre-pass collecting section headings (for `\tableofcontents`) and `\label{...}` -> number map.
fn collect_outline_and_labels(doc: &LatexDocument) -> (Vec<(String, String)>, HashMap<String, String>) {
    let mut toc = Vec::new();
    let mut labels = HashMap::new();
    let mut sec = 0usize;
    let mut sub = 0usize;
    let mut subsub = 0usize;
    let mut fig = 0usize;
    let mut tbl = 0usize;
    let mut eq = 0usize;

    for block in &doc.blocks {
        match block {
            BlockNode::Heading {
                level,
                numbered,
                text,
                label,
            } => {
                let num = if *numbered {
                    match level {
                        HeadingLevel::Section => {
                            sec += 1;
                            sub = 0;
                            subsub = 0;
                            format!("{}", sec)
                        }
                        HeadingLevel::Subsection => {
                            sub += 1;
                            subsub = 0;
                            format!("{}.{}", sec, sub)
                        }
                        HeadingLevel::Subsubsection => {
                            subsub += 1;
                            format!("{}.{}.{}", sec, sub, subsub)
                        }
                    }
                } else {
                    String::new()
                };
                if !num.is_empty() && !label.trim().is_empty() {
                    labels.insert(label.trim().to_string(), num.clone());
                }
                let indent = match level {
                    HeadingLevel::Section => "",
                    HeadingLevel::Subsection => "    ",
                    HeadingLevel::Subsubsection => "        ",
                };
                toc.push((format!("{}{}", indent, num), text.trim().to_string()));
            }
            BlockNode::DisplayMath {
                numbered: true,
                label,
                ..
            } => {
                eq += 1;
                if !label.trim().is_empty() {
                    labels.insert(label.trim().to_string(), eq.to_string());
                }
            }
            BlockNode::Figure { label, .. }
            | BlockNode::Drawing { label, .. }
            | BlockNode::Chart { label, .. } => {
                fig += 1;
                if !label.trim().is_empty() {
                    labels.insert(label.trim().to_string(), fig.to_string());
                }
            }
            BlockNode::Table { label, .. } => {
                tbl += 1;
                if !label.trim().is_empty() {
                    labels.insert(label.trim().to_string(), tbl.to_string());
                }
            }
            _ => {}
        }
    }

    (toc, labels)
}

pub fn typeset_document(
    doc: &LatexDocument,
    bib_entries: &[BibEntry],
    paper: PaperSize,
) -> Vec<TypesetPage> {
    typeset_document_with_options(doc, bib_entries, paper, 11.0, 64.0)
}

pub fn typeset_document_with_options(
    doc: &LatexDocument,
    bib_entries: &[BibEntry],
    paper: PaperSize,
    base_font: f32,
    margin: f32,
) -> Vec<TypesetPage> {
    let (page_w, page_h) = paper.dimensions_pt();
    let content_w = page_w - margin * 2.0;
    let bottom_limit = page_h - margin - 20.0;

    let (toc_entries, label_map) = collect_outline_and_labels(doc);

    let mut pages = vec![TypesetPage {
        page_number: 1,
        width_pt: page_w,
        height_pt: page_h,
        elements: Vec::new(),
    }];
    let mut y = margin;

    let mut sec_num = 0usize;
    let mut subsec_num = 0usize;
    let mut subsubsec_num = 0usize;
    let mut eq_num = 0usize;
    let mut fig_num = 0usize;
    let mut tbl_num = 0usize;

    let mut cite_map: HashMap<String, usize> = HashMap::new();
    let mut cite_order: Vec<String> = Vec::new();

    let ensure_space = |pages: &mut Vec<TypesetPage>, y: &mut f32, needed: f32| {
        if *y + needed > bottom_limit {
            let next_num = pages.len() + 1;
            pages.push(TypesetPage {
                page_number: next_num,
                width_pt: page_w,
                height_pt: page_h,
                elements: Vec::new(),
            });
            *y = margin;
        }
    };

    if doc.metadata.has_maketitle {
        if let Some(ref title) = doc.metadata.title {
            if !title.trim().is_empty() {
                for line in wrap_text(title.trim(), content_w, 20.0) {
                    let est_w = estimate_width(&line, 20.0, FontStyle::Bold);
                    let x = margin + ((content_w - est_w) * 0.5).max(0.0);
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: x,
                            y_pt: y,
                            size_pt: 20.0,
                            style: FontStyle::Bold,
                            color: DrawColor::Black,
                            pdf_text: sanitize_pdf_ascii(&line),
                            text: line,
                        },
                    ));
                    y += 26.0;
                }
            }
        }
        if let Some(ref author) = doc.metadata.author {
            let clean_author = author.replace("\\and", "  •  ");
            if !clean_author.trim().is_empty() {
                let est_w = estimate_width(&clean_author, 12.0, FontStyle::Regular);
                let x = margin + ((content_w - est_w) * 0.5).max(0.0);
                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                    PositionedRun {
                        x_pt: x,
                        y_pt: y,
                        size_pt: 12.0,
                        style: FontStyle::Regular,
                        color: DrawColor::Black,
                        pdf_text: sanitize_pdf_ascii(&clean_author),
                        text: clean_author,
                    },
                ));
                y += 18.0;
            }
        }
        if let Some(ref date) = doc.metadata.date {
            let clean_date = if date.trim() == "\\today" {
                "2026".to_string()
            } else {
                date.trim().to_string()
            };
            if !clean_date.is_empty() {
                let est_w = estimate_width(&clean_date, 10.5, FontStyle::Italic);
                let x = margin + ((content_w - est_w) * 0.5).max(0.0);
                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                    PositionedRun {
                        x_pt: x,
                        y_pt: y,
                        size_pt: 10.5,
                        style: FontStyle::Italic,
                        color: DrawColor::Gray,
                        pdf_text: sanitize_pdf_ascii(&clean_date),
                        text: clean_date,
                    },
                ));
                y += 16.0;
            }
        }
        y += 6.0;
        pages.last_mut().unwrap().elements.push(LayoutElement::Line {
            x1: margin,
            y1: y,
            x2: page_w - margin,
            y2: y,
            thickness: 0.75,
            arrow: false,
            color: DrawColor::Gray,
        });
        y += 18.0;
    }

    for block in &doc.blocks {
        match block {
            BlockNode::Heading {
                level,
                numbered,
                text,
                ..
            } => {
                let (size, gap_before, gap_after) = match level {
                    HeadingLevel::Section => (base_font + 4.0, 12.0, 8.0),
                    HeadingLevel::Subsection => (base_font + 2.0, 10.0, 6.0),
                    HeadingLevel::Subsubsection => (base_font + 0.5, 8.0, 5.0),
                };
                y += gap_before;
                ensure_space(&mut pages, &mut y, size + 24.0);

                let prefix = if *numbered {
                    match level {
                        HeadingLevel::Section => {
                            sec_num += 1;
                            subsec_num = 0;
                            subsubsec_num = 0;
                            format!("{}. ", sec_num)
                        }
                        HeadingLevel::Subsection => {
                            subsec_num += 1;
                            subsubsec_num = 0;
                            format!("{}.{} ", sec_num, subsec_num)
                        }
                        HeadingLevel::Subsubsection => {
                            subsubsec_num += 1;
                            format!("{}.{}.{} ", sec_num, subsec_num, subsubsec_num)
                        }
                    }
                } else {
                    String::new()
                };

                let full = format!("{}{}", prefix, text.trim());
                for line in wrap_text(&full, content_w, size) {
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin,
                            y_pt: y,
                            size_pt: size,
                            style: FontStyle::Bold,
                            color: DrawColor::Black,
                            pdf_text: sanitize_pdf_ascii(&line),
                            text: line,
                        },
                    ));
                    y += size * 1.35;
                }
                y += gap_after;
            }
            BlockNode::Paragraph { text } => {
                let runs = parse_inline_runs(text, &label_map, &mut cite_map, &mut cite_order);
                layout_inline_runs(
                    &runs,
                    margin,
                    content_w,
                    base_font,
                    base_font * 1.42,
                    &mut pages,
                    &mut y,
                    &ensure_space,
                );
                y += 8.0;
            }
            BlockNode::DisplayMath {
                latex, numbered, ..
            } => {
                ensure_space(&mut pages, &mut y, 36.0);
                y += 6.0;
                let display_uni = format_math_unicode(latex);
                let display_pdf = format_math_pdf_ascii(latex);
                let est_w = estimate_width(&display_uni, base_font + 1.0, FontStyle::Italic);
                let x = margin + ((content_w - est_w) * 0.5).max(0.0);

                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                    PositionedRun {
                        x_pt: x,
                        y_pt: y,
                        size_pt: base_font + 1.0,
                        style: FontStyle::Italic,
                        color: DrawColor::Black,
                        text: display_uni,
                        pdf_text: display_pdf,
                    },
                ));

                if *numbered {
                    eq_num += 1;
                    let tag = format!("({})", eq_num);
                    let tag_w = estimate_width(&tag, base_font, FontStyle::Regular);
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: page_w - margin - tag_w,
                            y_pt: y,
                            size_pt: base_font,
                            style: FontStyle::Regular,
                            color: DrawColor::Black,
                            pdf_text: tag.clone(),
                            text: tag,
                        },
                    ));
                }
                y += 24.0;
            }
            BlockNode::List { ordered, items } => {
                for (i, item) in items.iter().enumerate() {
                    ensure_space(&mut pages, &mut y, 18.0);
                    let marker = if *ordered {
                        format!("{}.", i + 1)
                    } else {
                        "•".to_string()
                    };
                    let pdf_marker = if *ordered {
                        format!("{}.", i + 1)
                    } else {
                        "-".to_string()
                    };
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin + 10.0,
                            y_pt: y,
                            size_pt: base_font,
                            style: FontStyle::Bold,
                            color: DrawColor::Black,
                            text: marker,
                            pdf_text: pdf_marker,
                        },
                    ));
                    let runs = parse_inline_runs(item, &label_map, &mut cite_map, &mut cite_order);
                    layout_inline_runs(
                        &runs,
                        margin + 26.0,
                        content_w - 26.0,
                        base_font,
                        base_font * 1.38,
                        &mut pages,
                        &mut y,
                        &ensure_space,
                    );
                    y += 3.0;
                }
                y += 6.0;
            }
            BlockNode::Drawing {
                caption,
                canvas_w,
                canvas_h,
                shapes,
                raw_tikz,
                ..
            } => {
                fig_num += 1;
                if let Some(raw) = raw_tikz {
                    let avail_h = (bottom_limit - y).max(160.0);
                    let (_, rw, rh) =
                        crate::latex::tikz::compile_tikz(raw, margin, y, content_w, avail_h);
                    if y + rh > bottom_limit && y > margin {
                        ensure_space(&mut pages, &mut y, rh + 24.0);
                    }
                    let max_h = (bottom_limit - y - 20.0).max(160.0);
                    let ox = margin + ((content_w - rw) * 0.5).max(0.0);
                    let (elems, _, final_h) =
                        crate::latex::tikz::compile_tikz(raw, ox, y, content_w, max_h);
                    pages.last_mut().unwrap().elements.extend(elems);
                    y += final_h + 10.0;
                    if !caption.trim().is_empty() {
                        let cap_line = format!("Figure {}: {}", fig_num, caption.trim());
                        let cw = estimate_width(&cap_line, 10.0, FontStyle::Italic);
                        pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                            PositionedRun {
                                x_pt: margin + ((content_w - cw) * 0.5).max(0.0),
                                y_pt: y,
                                size_pt: 10.0,
                                style: FontStyle::Italic,
                                color: DrawColor::Black,
                                pdf_text: sanitize_pdf_ascii(&cap_line),
                                text: cap_line,
                            },
                        ));
                        y += 20.0;
                    }
                    continue;
                }
                let fig_w = content_w * 0.85;
                let scale = fig_w / canvas_w.max(1.0);
                let fig_h = canvas_h * scale;
                ensure_space(&mut pages, &mut y, fig_h + 36.0);

                let ox = margin + (content_w - fig_w) * 0.5;
                let oy = y;

                pages.last_mut().unwrap().elements.push(LayoutElement::Rect {
                    x: ox,
                    y: oy,
                    w: fig_w,
                    h: fig_h,
                    stroke: 0.4,
                    fill: false,
                    color: DrawColor::Gray,
                });

                for shape in shapes {
                    match shape {
                        DrawShape::Rect {
                            x1,
                            y1,
                            x2,
                            y2,
                            color,
                            label,
                        } => {
                            let rx = ox + x1.min(*x2) * scale;
                            let ry = oy + y1.min(*y2) * scale;
                            let rw = (x2 - x1).abs() * scale;
                            let rh = (y2 - y1).abs() * scale;
                            pages.last_mut().unwrap().elements.push(LayoutElement::Rect {
                                x: rx,
                                y: ry,
                                w: rw,
                                h: rh,
                                stroke: 1.2,
                                fill: false,
                                color: *color,
                            });
                            if !label.trim().is_empty() {
                                let lw = estimate_width(label.trim(), 9.5, FontStyle::Regular);
                                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                                    PositionedRun {
                                        x_pt: rx + (rw - lw) * 0.5,
                                        y_pt: ry + (rh - 9.5) * 0.5,
                                        size_pt: 9.5,
                                        style: FontStyle::Regular,
                                        color: *color,
                                        pdf_text: sanitize_pdf_ascii(label.trim()),
                                        text: label.trim().to_string(),
                                    },
                                ));
                            }
                        }
                        DrawShape::Circle {
                            cx,
                            cy,
                            r,
                            color,
                            label,
                        } => {
                            let pcx = ox + cx * scale;
                            let pcy = oy + cy * scale;
                            let pr = r * scale;
                            pages
                                .last_mut()
                                .unwrap()
                                .elements
                                .push(LayoutElement::Circle {
                                    cx: pcx,
                                    cy: pcy,
                                    r: pr,
                                    stroke: 1.2,
                                    fill: false,
                                    color: *color,
                                });
                            if !label.trim().is_empty() {
                                let lw = estimate_width(label.trim(), 9.5, FontStyle::Regular);
                                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                                    PositionedRun {
                                        x_pt: pcx - lw * 0.5,
                                        y_pt: pcy - 5.0,
                                        size_pt: 9.5,
                                        style: FontStyle::Regular,
                                        color: *color,
                                        pdf_text: sanitize_pdf_ascii(label.trim()),
                                        text: label.trim().to_string(),
                                    },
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
                            pages.last_mut().unwrap().elements.push(LayoutElement::Line {
                                x1: ox + x1 * scale,
                                y1: oy + y1 * scale,
                                x2: ox + x2 * scale,
                                y2: oy + y2 * scale,
                                thickness: 1.2,
                                arrow: *arrow,
                                color: *color,
                            });
                        }
                        DrawShape::Freehand {
                            points,
                            color,
                            stroke_width,
                        } => {
                            let mapped: Vec<(f32, f32)> =
                                points.iter().map(|&(px, py)| (ox + px * scale, oy + py * scale)).collect();
                            if mapped.len() >= 2 {
                                pages
                                    .last_mut()
                                    .unwrap()
                                    .elements
                                    .push(LayoutElement::Polyline {
                                        points: mapped,
                                        thickness: (*stroke_width * 0.75).max(0.8),
                                        color: *color,
                                    });
                            }
                        }
                        DrawShape::Label {
                            x,
                            y: ly,
                            text,
                            color,
                        } => {
                            let lw = estimate_width(text.trim(), 9.5, FontStyle::Regular);
                            pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                                PositionedRun {
                                    x_pt: ox + x * scale - lw * 0.5,
                                    y_pt: oy + ly * scale - 5.0,
                                    size_pt: 9.5,
                                    style: FontStyle::Regular,
                                    color: *color,
                                    pdf_text: sanitize_pdf_ascii(text.trim()),
                                    text: text.trim().to_string(),
                                },
                            ));
                        }
                    }
                }

                y += fig_h + 10.0;
                if !caption.trim().is_empty() {
                    let cap_line = format!("Figure {}: {}", fig_num, caption.trim());
                    let cw = estimate_width(&cap_line, 10.0, FontStyle::Italic);
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin + ((content_w - cw) * 0.5).max(0.0),
                            y_pt: y,
                            size_pt: 10.0,
                            style: FontStyle::Italic,
                            color: DrawColor::Black,
                            pdf_text: sanitize_pdf_ascii(&cap_line),
                            text: cap_line,
                        },
                    ));
                    y += 20.0;
                }
            }
            BlockNode::Chart {
                title,
                caption,
                kind,
                x_label,
                y_label,
                show_grid,
                series,
                ..
            } => {
                fig_num += 1;
                let chart_w = content_w * 0.88;
                let chart_h = 180.0;
                ensure_space(&mut pages, &mut y, chart_h + 36.0);
                let ox = margin + (content_w - chart_w) * 0.5;

                layout_chart(
                    &mut pages.last_mut().unwrap().elements,
                    ox,
                    y,
                    chart_w,
                    chart_h,
                    title,
                    x_label,
                    y_label,
                    *kind,
                    *show_grid,
                    series,
                );

                y += chart_h + 10.0;
                if !caption.trim().is_empty() {
                    let cap_line = format!("Figure {}: {}", fig_num, caption.trim());
                    let cw = estimate_width(&cap_line, 10.0, FontStyle::Italic);
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin + ((content_w - cw) * 0.5).max(0.0),
                            y_pt: y,
                            size_pt: 10.0,
                            style: FontStyle::Italic,
                            color: DrawColor::Black,
                            pdf_text: sanitize_pdf_ascii(&cap_line),
                            text: cap_line,
                        },
                    ));
                    y += 20.0;
                }
            }
            BlockNode::Figure { path, caption, .. } => {
                fig_num += 1;
                ensure_space(&mut pages, &mut y, 110.0);
                let box_h = 72.0;
                let box_w = content_w * 0.75;
                let box_x = margin + (content_w - box_w) * 0.5;
                pages.last_mut().unwrap().elements.push(LayoutElement::Rect {
                    x: box_x,
                    y,
                    w: box_w,
                    h: box_h,
                    stroke: 0.75,
                    fill: false,
                    color: DrawColor::Gray,
                });
                let placeholder = format!("[Image: {}]", path);
                let pw = estimate_width(&placeholder, 10.0, FontStyle::Monospace);
                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                    PositionedRun {
                        x_pt: box_x + ((box_w - pw) * 0.5).max(8.0),
                        y_pt: y + box_h * 0.5 - 5.0,
                        size_pt: 10.0,
                        style: FontStyle::Monospace,
                        color: DrawColor::Gray,
                        pdf_text: sanitize_pdf_ascii(&placeholder),
                        text: placeholder,
                    },
                ));
                y += box_h + 10.0;
                let cap_line = format!("Figure {}: {}", fig_num, caption.trim());
                let cw = estimate_width(&cap_line, 10.0, FontStyle::Italic);
                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                    PositionedRun {
                        x_pt: margin + ((content_w - cw) * 0.5).max(0.0),
                        y_pt: y,
                        size_pt: 10.0,
                        style: FontStyle::Italic,
                        color: DrawColor::Black,
                        pdf_text: sanitize_pdf_ascii(&cap_line),
                        text: cap_line,
                    },
                ));
                y += 20.0;
            }
            BlockNode::Table {
                caption,
                headers,
                rows,
                ..
            } => {
                tbl_num += 1;
                let total_rows = 1 + rows.len();
                let row_h = 20.0;
                let needed = 24.0 + (total_rows as f32) * row_h + 14.0;
                ensure_space(&mut pages, &mut y, needed);

                if !caption.trim().is_empty() {
                    let cap = format!("Table {}: {}", tbl_num, caption.trim());
                    let cw = estimate_width(&cap, 10.0, FontStyle::Bold);
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin + ((content_w - cw) * 0.5).max(0.0),
                            y_pt: y,
                            size_pt: 10.0,
                            style: FontStyle::Bold,
                            color: DrawColor::Black,
                            pdf_text: sanitize_pdf_ascii(&cap),
                            text: cap,
                        },
                    ));
                    y += 18.0;
                }

                let cols = headers.len().max(1);
                let col_w = content_w / cols as f32;

                pages.last_mut().unwrap().elements.push(LayoutElement::Line {
                    x1: margin,
                    y1: y,
                    x2: margin + content_w,
                    y2: y,
                    thickness: 1.0,
                    arrow: false,
                    color: DrawColor::Black,
                });

                for (c, h) in headers.iter().enumerate() {
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin + c as f32 * col_w + 6.0,
                            y_pt: y + 5.0,
                            size_pt: 10.0,
                            style: FontStyle::Bold,
                            color: DrawColor::Black,
                            pdf_text: sanitize_pdf_ascii(h),
                            text: h.clone(),
                        },
                    ));
                }
                y += row_h;
                pages.last_mut().unwrap().elements.push(LayoutElement::Line {
                    x1: margin,
                    y1: y,
                    x2: margin + content_w,
                    y2: y,
                    thickness: 0.75,
                    arrow: false,
                    color: DrawColor::Black,
                });

                for r in rows {
                    for (c, cell) in r.iter().enumerate().take(cols) {
                        pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                            PositionedRun {
                                x_pt: margin + c as f32 * col_w + 6.0,
                                y_pt: y + 5.0,
                                size_pt: 10.0,
                                style: FontStyle::Regular,
                                color: DrawColor::Black,
                                pdf_text: sanitize_pdf_ascii(cell),
                                text: cell.clone(),
                            },
                        ));
                    }
                    y += row_h;
                }

                pages.last_mut().unwrap().elements.push(LayoutElement::Line {
                    x1: margin,
                    y1: y,
                    x2: margin + content_w,
                    y2: y,
                    thickness: 1.0,
                    arrow: false,
                    color: DrawColor::Black,
                });
                y += 14.0;
            }
            BlockNode::RawLatex { code } => {
                let t = code.trim();
                if t.starts_with("\\newpage") {
                    let next_num = pages.len() + 1;
                    pages.push(TypesetPage {
                        page_number: next_num,
                        width_pt: page_w,
                        height_pt: page_h,
                        elements: Vec::new(),
                    });
                    y = margin;
                } else if t.starts_with("\\tableofcontents") && !toc_entries.is_empty() {
                    ensure_space(&mut pages, &mut y, 36.0);
                    pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                        PositionedRun {
                            x_pt: margin,
                            y_pt: y,
                            size_pt: base_font + 3.0,
                            style: FontStyle::Bold,
                            color: DrawColor::Black,
                            text: "Contents".to_string(),
                            pdf_text: "Contents".to_string(),
                        },
                    ));
                    y += 20.0;
                    for (num, heading) in &toc_entries {
                        ensure_space(&mut pages, &mut y, 16.0);
                        let line = if num.trim().is_empty() {
                            heading.clone()
                        } else {
                            format!("{}  {}", num, heading)
                        };
                        pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                            PositionedRun {
                                x_pt: margin,
                                y_pt: y,
                                size_pt: base_font - 0.5,
                                style: FontStyle::Regular,
                                color: DrawColor::Black,
                                pdf_text: sanitize_pdf_ascii(&line),
                                text: line,
                            },
                        ));
                        y += 15.0;
                    }
                    y += 10.0;
                }
            }
        }
    }

    if !cite_order.is_empty() {
        y += 12.0;
        ensure_space(&mut pages, &mut y, 40.0);
        pages.last_mut().unwrap().elements.push(LayoutElement::Text(
            PositionedRun {
                x_pt: margin,
                y_pt: y,
                size_pt: base_font + 3.0,
                style: FontStyle::Bold,
                color: DrawColor::Black,
                text: "References".to_string(),
                pdf_text: "References".to_string(),
            },
        ));
        y += 22.0;

        for (idx, key) in cite_order.iter().enumerate() {
            ensure_space(&mut pages, &mut y, 18.0);
            let entry_text = if let Some(b) = bib_entries.iter().find(|e| &e.key == key) {
                format!(
                    "[{}] {}. {} ({}).",
                    idx + 1,
                    b.author.as_deref().unwrap_or("Unknown Author"),
                    b.title.as_deref().unwrap_or(key),
                    b.year.as_deref().unwrap_or("n.d.")
                )
            } else {
                format!("[{}] {}", idx + 1, key)
            };
            for line in wrap_text(&entry_text, content_w, 10.0) {
                pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                    PositionedRun {
                        x_pt: margin,
                        y_pt: y,
                        size_pt: 10.0,
                        style: FontStyle::Regular,
                        color: DrawColor::Black,
                        pdf_text: sanitize_pdf_ascii(&line),
                        text: line,
                    },
                ));
                y += 14.0;
            }
        }
    }

    for page in &mut pages {
        let num_str = page.page_number.to_string();
        let nw = estimate_width(&num_str, 10.0, FontStyle::Regular);
        page.elements.push(LayoutElement::Text(PositionedRun {
            x_pt: (page.width_pt - nw) * 0.5,
            y_pt: page.height_pt - 36.0,
            size_pt: 10.0,
            style: FontStyle::Regular,
            color: DrawColor::Gray,
            pdf_text: num_str.clone(),
            text: num_str,
        }));
    }

    pages
}

struct InlineSpan {
    style: FontStyle,
    text: String,
    pdf_text: String,
}

fn parse_inline_runs(
    input: &str,
    label_map: &HashMap<String, String>,
    cite_map: &mut HashMap<String, usize>,
    cite_order: &mut Vec<String>,
) -> Vec<InlineSpan> {
    let mut spans = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut buf = String::new();

    let flush_plain = |buf: &mut String, spans: &mut Vec<InlineSpan>| {
        if !buf.is_empty() {
            let t = std::mem::take(buf);
            spans.push(InlineSpan {
                style: FontStyle::Regular,
                pdf_text: sanitize_pdf_ascii(&t),
                text: t,
            });
        }
    };

    while i < bytes.len() {
        let rest = &input[i..];

        if let Some((cmd_len, style)) = match_inline_style(rest) {
            if let Some((inner, consumed)) = extract_braced(&rest[cmd_len..]) {
                flush_plain(&mut buf, &mut spans);
                spans.push(InlineSpan {
                    style,
                    pdf_text: sanitize_pdf_ascii(inner),
                    text: inner.to_string(),
                });
                i += cmd_len + consumed;
                continue;
            }
        }

        if rest.starts_with("\\ref{") {
            if let Some((inner, consumed)) = extract_braced(&rest[4..]) {
                flush_plain(&mut buf, &mut spans);
                let resolved = label_map
                    .get(inner.trim())
                    .cloned()
                    .unwrap_or_else(|| "??".to_string());
                spans.push(InlineSpan {
                    style: FontStyle::Regular,
                    pdf_text: resolved.clone(),
                    text: resolved,
                });
                i += 4 + consumed;
                continue;
            }
        }

        if rest.starts_with("\\cite{") {
            if let Some((inner, consumed)) = extract_braced(&rest[5..]) {
                flush_plain(&mut buf, &mut spans);
                let mut nums = Vec::new();
                for k in inner.split(',') {
                    let key = k.trim();
                    if key.is_empty() {
                        continue;
                    }
                    let num = if let Some(&n) = cite_map.get(key) {
                        n
                    } else {
                        let n = cite_order.len() + 1;
                        cite_map.insert(key.to_string(), n);
                        cite_order.push(key.to_string());
                        n
                    };
                    nums.push(num.to_string());
                }
                let cite_str = format!("[{}]", nums.join(", "));
                spans.push(InlineSpan {
                    style: FontStyle::Regular,
                    pdf_text: cite_str.clone(),
                    text: cite_str,
                });
                i += 5 + consumed;
                continue;
            }
        }

        if rest.starts_with('$') {
            if let Some(end_dollar) = rest[1..].find('$') {
                flush_plain(&mut buf, &mut spans);
                let math_src = &rest[1..1 + end_dollar];
                spans.push(InlineSpan {
                    style: FontStyle::Italic,
                    text: format_math_unicode(math_src),
                    pdf_text: format_math_pdf_ascii(math_src),
                });
                i += end_dollar + 2;
                continue;
            }
        }

        let ch = rest.chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }

    flush_plain(&mut buf, &mut spans);
    spans
}

fn match_inline_style(rest: &str) -> Option<(usize, FontStyle)> {
    if rest.starts_with("\\textbf{") {
        Some((7, FontStyle::Bold))
    } else if rest.starts_with("\\textit{") || rest.starts_with("\\emph{") {
        let len = if rest.starts_with("\\textit{") { 7 } else { 5 };
        Some((len, FontStyle::Italic))
    } else if rest.starts_with("\\texttt{") {
        Some((7, FontStyle::Monospace))
    } else {
        None
    }
}

fn extract_braced(s: &str) -> Option<(&str, usize)> {
    if !s.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&s[1..idx], idx + 1));
                }
            }
            _ => {}
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn layout_inline_runs<F>(
    spans: &[InlineSpan],
    start_x: f32,
    max_width: f32,
    font_size: f32,
    line_height: f32,
    pages: &mut Vec<TypesetPage>,
    y: &mut f32,
    ensure_space: &F,
) where
    F: Fn(&mut Vec<TypesetPage>, &mut f32, f32),
{
    let mut cursor_x = start_x;
    ensure_space(pages, y, line_height);

    for span in spans {
        for (w_idx, word) in span.text.split_inclusive(' ').enumerate() {
            let pdf_word = span
                .pdf_text
                .split_inclusive(' ')
                .nth(w_idx)
                .unwrap_or(word);
            let w_pt = estimate_width(word, font_size, span.style);
            if cursor_x + w_pt > start_x + max_width && cursor_x > start_x {
                *y += line_height;
                ensure_space(pages, y, line_height);
                cursor_x = start_x;
            }
            pages.last_mut().unwrap().elements.push(LayoutElement::Text(
                PositionedRun {
                    x_pt: cursor_x,
                    y_pt: *y,
                    size_pt: font_size,
                    style: span.style,
                    color: DrawColor::Black,
                    text: word.to_string(),
                    pdf_text: sanitize_pdf_ascii(pdf_word),
                },
            ));
            cursor_x += w_pt;
        }
    }
    *y += line_height;
}

fn wrap_text(text: &str, max_width: f32, font_size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };
        if estimate_width(&candidate, font_size, FontStyle::Regular) > max_width
            && !current.is_empty()
        {
            lines.push(current);
            current = word.to_string();
        } else {
            current = candidate;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

pub fn estimate_width(text: &str, size_pt: f32, style: FontStyle) -> f32 {
    let factor = match style {
        FontStyle::Monospace => 0.60,
        FontStyle::Bold => 0.54,
        FontStyle::Regular | FontStyle::Italic => 0.50,
    };
    text.chars().count() as f32 * size_pt * factor
}

pub fn sanitize_pdf_ascii(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii() && !c.is_control() {
                c
            } else {
                match c {
                    '•' => '-',
                    '–' | '—' => '-',
                    '“' | '”' => '"',
                    '‘' | '’' => '\'',
                    _ => ' ',
                }
            }
        })
        .collect()
}
