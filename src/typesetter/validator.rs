use crate::latex::bibtex::BibEntry;
use serde::Serialize;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum DiagnosticLevel {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    pub line: Option<usize>,
    pub message: String,
}

pub fn validate_latex(source: &str, bib_entries: &[BibEntry]) -> Vec<Diagnostic> {
    let mut diags = Vec::new();

    let mut brace_depth: isize = 0;
    let mut env_stack: Vec<(String, usize)> = Vec::new();
    let mut defined_labels: HashSet<String> = HashSet::new();
    let mut used_refs: Vec<(String, usize)> = Vec::new();
    let mut has_begin_doc = false;
    let mut has_end_doc = false;

    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line);

        let mut escaped = false;
        for ch in line.chars() {
            if escaped {
                escaped = false;
                continue;
            }
            match ch {
                '\\' => escaped = true,
                '{' => brace_depth += 1,
                '}' => {
                    brace_depth -= 1;
                    if brace_depth < 0 {
                        diags.push(Diagnostic {
                            level: DiagnosticLevel::Error,
                            line: Some(line_no),
                            message: "Unexpected closing brace '}'.".to_string(),
                        });
                        brace_depth = 0;
                    }
                }
                _ => {}
            }
        }

        let mut scan = line;
        while let Some(pos) = scan.find("\\begin{") {
            let after = &scan[pos + 7..];
            if let Some(end) = after.find('}') {
                let env = after[..end].to_string();
                if env == "document" {
                    has_begin_doc = true;
                }
                env_stack.push((env, line_no));
                scan = &after[end + 1..];
            } else {
                break;
            }
        }

        let mut scan_end = line;
        while let Some(pos) = scan_end.find("\\end{") {
            let after = &scan_end[pos + 5..];
            if let Some(end) = after.find('}') {
                let env = &after[..end];
                if env == "document" {
                    has_end_doc = true;
                }
                match env_stack.pop() {
                    Some((open_env, open_line)) if open_env != env => {
                        diags.push(Diagnostic {
                            level: DiagnosticLevel::Error,
                            line: Some(line_no),
                            message: format!(
                                "Mismatched \\end{{{}}} (expected \\end{{{}}} opened on line {}).",
                                env, open_env, open_line
                            ),
                        });
                    }
                    None => {
                        diags.push(Diagnostic {
                            level: DiagnosticLevel::Error,
                            line: Some(line_no),
                            message: format!("Stray \\end{{{}}} with no matching \\begin.", env),
                        });
                    }
                    _ => {}
                }
                scan_end = &after[end + 1..];
            } else {
                break;
            }
        }

        // Collect \label{...} and \ref{...}
        let mut lscan = line;
        while let Some(pos) = lscan.find("\\label{") {
            let after = &lscan[pos + 7..];
            if let Some(end) = after.find('}') {
                let lbl_name = after[..end].trim().to_string();
                if !lbl_name.is_empty() && !defined_labels.insert(lbl_name.clone()) {
                    diags.push(Diagnostic {
                        level: DiagnosticLevel::Warning,
                        line: Some(line_no),
                        message: format!("Duplicate \\label{{{}}} defined.", lbl_name),
                    });
                }
                lscan = &after[end + 1..];
            } else {
                break;
            }
        }
        let mut rscan = line;
        while let Some(pos) = rscan.find("\\ref{") {
            let after = &rscan[pos + 5..];
            if let Some(end) = after.find('}') {
                used_refs.push((after[..end].trim().to_string(), line_no));
                rscan = &after[end + 1..];
            } else {
                break;
            }
        }

        if line.contains('&') && line.contains("\\\\") {
            for cell in line.split('&') {
                if cell.trim().len() > 80 {
                    diags.push(Diagnostic {
                        level: DiagnosticLevel::Warning,
                        line: Some(line_no),
                        message: "Oversized table cell (>80 chars) may overflow page margin.".to_string(),
                    });
                    break;
                }
            }
        }

        if !bib_entries.is_empty() {
            let mut cscan = line;
            while let Some(pos) = cscan.find("\\cite{") {
                let after = &cscan[pos + 6..];
                if let Some(end) = after.find('}') {
                    for key in after[..end].split(',') {
                        let k = key.trim();
                        if !k.is_empty() && !bib_entries.iter().any(|b| b.key == k) {
                            diags.push(Diagnostic {
                                level: DiagnosticLevel::Warning,
                                line: Some(line_no),
                                message: format!("Undefined citation key '{}'.", k),
                            });
                        }
                    }
                    cscan = &after[end + 1..];
                } else {
                    break;
                }
            }
        }
    }

    for (ref_key, line_no) in used_refs {
        if !ref_key.is_empty() && !defined_labels.contains(&ref_key) {
            diags.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                line: Some(line_no),
                message: format!("Undefined cross-reference \\ref{{{}}}.", ref_key),
            });
        }
    }

    if brace_depth > 0 {
        diags.push(Diagnostic {
            level: DiagnosticLevel::Error,
            line: None,
            message: format!("{} unclosed '{{' brace(s) at end of document.", brace_depth),
        });
    }
    for (open_env, open_line) in env_stack {
        diags.push(Diagnostic {
            level: DiagnosticLevel::Error,
            line: Some(open_line),
            message: format!("Unclosed environment \\begin{{{}}}.", open_env),
        });
    }
    if has_begin_doc && !has_end_doc {
        diags.push(Diagnostic {
            level: DiagnosticLevel::Error,
            line: None,
            message: "Missing \\end{document}.".to_string(),
        });
    }

    diags
}

fn strip_comment(line: &str) -> &str {
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if ch == '%' {
            return &line[..idx];
        }
    }
    line
}
