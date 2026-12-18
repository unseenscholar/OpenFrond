use crate::typesetter::{FontStyle, LayoutElement, TypesetPage};

/// Pure-Rust PDF 1.4 writer supporting text, lines, arrowheads, freehand polylines,
/// filled/stroked rectangles (bars/diagrams), and filled/stroked cubic Bézier circles.
pub fn write_pdf_bytes(pages: &[TypesetPage]) -> Vec<u8> {
    let mut out = Vec::<u8>::new();
    let mut offsets = Vec::<usize>::new();

    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let page_count = pages.len().max(1);
    let mut kids_refs = String::new();
    for i in 0..page_count {
        kids_refs.push_str(&format!("{} 0 R ", 7 + i * 2));
    }

    push_obj(&mut out, &mut offsets, 1, "<< /Type /Catalog /Pages 2 0 R >>");
    push_obj(
        &mut out,
        &mut offsets,
        2,
        &format!(
            "<< /Type /Pages /Kids [ {}] /Count {} >>",
            kids_refs, page_count
        ),
    );
    push_obj(&mut out, &mut offsets, 3, "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>");
    push_obj(&mut out, &mut offsets, 4, "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold >>");
    push_obj(&mut out, &mut offsets, 5, "<< /Type /Font /Subtype /Type1 /BaseFont /Times-Italic >>");
    push_obj(&mut out, &mut offsets, 6, "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>");

    let font_dict = "<< /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >>";

    for (i, page) in pages.iter().enumerate() {
        let page_id = 7 + i * 2;
        let content_id = 8 + i * 2;
        let page_body = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font {} >> /Contents {} 0 R >>",
            page.width_pt, page.height_pt, font_dict, content_id
        );
        push_obj(&mut out, &mut offsets, page_id, &page_body);

        let stream = build_page_stream(page);
        let stream_obj = format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            stream.len(),
            stream
        );
        push_obj(&mut out, &mut offsets, content_id, &stream_obj);
    }

    let xref_offset = out.len();
    let total_objs = offsets.len() + 1;
    out.extend_from_slice(format!("xref\n0 {}\n", total_objs).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        out.extend_from_slice(format!("{:010} 00000 n \n", off).as_bytes());
    }

    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
            total_objs, xref_offset
        )
        .as_bytes(),
    );

    out
}

fn push_obj(out: &mut Vec<u8>, offsets: &mut Vec<usize>, id: usize, body: &str) {
    offsets.push(out.len());
    out.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", id, body).as_bytes());
}

fn build_page_stream(page: &TypesetPage) -> String {
    let mut s = String::new();

    for elem in &page.elements {
        match elem {
            LayoutElement::Text(run) => {
                let (r, g, b) = run.color.rgb_f32();
                let font_key = match run.style {
                    FontStyle::Regular => "F1",
                    FontStyle::Bold => "F2",
                    FontStyle::Italic => "F3",
                    FontStyle::Monospace => "F4",
                };
                let pdf_y = (page.height_pt - run.y_pt - run.size_pt).max(0.0);
                let escaped = escape_pdf_string(&run.pdf_text);
                s.push_str(&format!(
                    "{:.3} {:.3} {:.3} rg BT /{} {:.2} Tf 1 0 0 1 {:.2} {:.2} Tm ({}) Tj ET\n",
                    r, g, b, font_key, run.size_pt, run.x_pt, pdf_y, escaped
                ));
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
                let (r, g, b) = color.rgb_f32();
                let py1 = page.height_pt - y1;
                let py2 = page.height_pt - y2;
                s.push_str(&format!(
                    "{:.3} {:.3} {:.3} RG {:.2} w {:.2} {:.2} m {:.2} {:.2} l S\n",
                    r, g, b, thickness, x1, py1, x2, py2
                ));
                if *arrow {
                    let dx = x2 - x1;
                    let dy = py2 - py1;
                    let len = (dx * dx + dy * dy).sqrt();
                    if len > 1.0 {
                        let ux = dx / len;
                        let uy = dy / len;
                        let px = -uy;
                        let py = ux;
                        let hl = 7.0;
                        let hw = 3.2;
                        s.push_str(&format!(
                            "{:.3} {:.3} {:.3} rg {:.2} {:.2} m {:.2} {:.2} l {:.2} {:.2} l h f\n",
                            r,
                            g,
                            b,
                            x2,
                            py2,
                            x2 - ux * hl + px * hw,
                            py2 - uy * hl + py * hw,
                            x2 - ux * hl - px * hw,
                            py2 - uy * hl - py * hw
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
                    let (r, g, b) = color.rgb_f32();
                    s.push_str(&format!(
                        "{:.3} {:.3} {:.3} RG {:.2} w 1 J 1 j {:.2} {:.2} m ",
                        r,
                        g,
                        b,
                        thickness,
                        points[0].0,
                        page.height_pt - points[0].1
                    ));
                    for &(px, py) in points.iter().skip(1) {
                        s.push_str(&format!("{:.2} {:.2} l ", px, page.height_pt - py));
                    }
                    s.push_str("S\n");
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
                let (r, g, b) = color.rgb_f32();
                let py = page.height_pt - y - h;
                if *fill {
                    s.push_str(&format!(
                        "{:.3} {:.3} {:.3} rg {:.3} {:.3} {:.3} RG {:.2} w {:.2} {:.2} {:.2} {:.2} re B\n",
                        r, g, b, r, g, b, stroke, x, py, w, h
                    ));
                } else {
                    s.push_str(&format!(
                        "{:.3} {:.3} {:.3} RG {:.2} w {:.2} {:.2} {:.2} {:.2} re S\n",
                        r, g, b, stroke, x, py, w, h
                    ));
                }
            }
            LayoutElement::Circle {
                cx,
                cy,
                r: rad,
                stroke,
                fill,
                color,
            } => {
                let (r, g, b) = color.rgb_f32();
                let pcy = page.height_pt - cy;
                let k = 0.55228475 * rad;
                let op = if *fill { "B" } else { "S" };
                s.push_str(&format!(
                    "{:.3} {:.3} {:.3} rg {:.3} {:.3} {:.3} RG {:.2} w {:.2} {:.2} m \
                     {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
                     {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
                     {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c \
                     {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} c {}\n",
                    r, g, b, r, g, b, stroke,
                    cx + rad, pcy,
                    cx + rad, pcy + k, cx + k, pcy + rad, cx, pcy + rad,
                    cx - k, pcy + rad, cx - rad, pcy + k, cx - rad, pcy,
                    cx - rad, pcy - k, cx - k, pcy - rad, cx, pcy - rad,
                    cx + k, pcy - rad, cx + rad, pcy - k, cx + rad, pcy,
                    op
                ));
            }
            LayoutElement::Polygon {
                points,
                stroke,
                fill,
                color,
            } => {
                if points.len() >= 3 {
                    let (r, g, b) = color.rgb_f32();
                    s.push_str(&format!(
                        "{:.3} {:.3} {:.3} rg {:.3} {:.3} {:.3} RG {:.2} w 0 j {:.2} {:.2} m ",
                        r,
                        g,
                        b,
                        r,
                        g,
                        b,
                        stroke.max(0.0),
                        points[0].0,
                        page.height_pt - points[0].1
                    ));
                    for &(px, py) in points.iter().skip(1) {
                        s.push_str(&format!("{:.2} {:.2} l ", px, page.height_pt - py));
                    }
                    let op = match (*fill, *stroke > 0.0) {
                        (true, true) => "h B
",
                        (true, false) => "h f
",
                        (false, _) => "h S
",
                    };
                    s.push_str(op);
                }
            }
        }
    }

    s
}

fn escape_pdf_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PaperSize;
    use crate::latex::parser::parse_latex;
    use crate::project::templates::DocumentTemplate;
    use crate::typesetter::typeset_document;

    #[test]
    fn generates_pdf_with_charts_and_freehand_paths() {
        let doc = parse_latex(DocumentTemplate::Article.source());
        let pages = typeset_document(&doc, &[], PaperSize::A4);
        let pdf = write_pdf_bytes(&pages);
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains(" re S"));
        assert!(text.contains(" c "));
        assert!(text.contains("1 J 1 j")); // rounded polyline caps/joins
        assert!(text.trim_end().ends_with("%%EOF"));
    }
}
