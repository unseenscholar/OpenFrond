use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BibEntry {
    pub entry_type: String,
    pub key: String,
    pub title: Option<String>,
    pub author: Option<String>,
    pub year: Option<String>,
}

pub fn parse_bibtex(input: &str) -> Vec<BibEntry> {
    let mut entries = Vec::new();
    for (idx, ch) in input.char_indices() {
        if ch != '@' {
            continue;
        }
        let rest = &input[idx + 1..];
        let Some(open_brace) = rest.find('{') else {
            break;
        };
        let entry_type = rest[..open_brace].trim().to_ascii_lowercase();
        if entry_type == "comment" || entry_type == "preamble" || entry_type == "string" {
            continue;
        }

        let after_brace = &rest[open_brace + 1..];
        let Some(comma_pos) = after_brace.find(',') else {
            continue;
        };
        let key = after_brace[..comma_pos].trim().to_string();
        if key.is_empty() {
            continue;
        }

        let body_start = idx + 1 + open_brace + 1 + comma_pos + 1;
        let mut depth = 1usize;
        let mut body_end = input.len();
        for (b_idx, b_ch) in input[body_start..].char_indices() {
            match b_ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        body_end = body_start + b_idx;
                        break;
                    }
                }
                _ => {}
            }
        }

        let body = &input[body_start..body_end];
        entries.push(BibEntry {
            entry_type,
            key,
            title: extract_field(body, "title"),
            author: extract_field(body, "author"),
            year: extract_field(body, "year"),
        });
    }
    entries
}

fn extract_field(body: &str, field_name: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        let Some(eq_idx) = trimmed.find('=') else {
            continue;
        };
        let name = trimmed[..eq_idx].trim().to_ascii_lowercase();
        if name != field_name {
            continue;
        }
        let val = trimmed[eq_idx + 1..].trim().trim_end_matches(',').trim();
        let cleaned = val
            .trim_start_matches('{')
            .trim_end_matches('}')
            .trim_start_matches('"')
            .trim_end_matches('"')
            .trim();
        if !cleaned.is_empty() {
            return Some(cleaned.to_string());
        }
    }
    None
}
