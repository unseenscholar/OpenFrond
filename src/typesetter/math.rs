pub fn format_math_unicode(latex: &str) -> String {
    let mut s = latex.trim().to_string();

    while let Some(pos) = s.find("\\frac") {
        if let Some((num, after_num)) = take_brace_group(&s[pos + 5..]) {
            if let Some((den, rest)) = take_brace_group(after_num) {
                s = format!("{}({})/({}){}", &s[..pos], num.trim(), den.trim(), rest);
                continue;
            }
        }
        break;
    }

    while let Some(pos) = s.find("\\sqrt") {
        if let Some((arg, rest)) = take_brace_group(&s[pos + 5..]) {
            s = format!("{}√({}){}", &s[..pos], arg.trim(), rest);
            continue;
        }
        break;
    }

    for wrapper in ["\\mathbf", "\\mathrm", "\\mathit", "\\mathcal", "\\text"] {
        while let Some(pos) = s.find(wrapper) {
            if let Some((arg, rest)) = take_brace_group(&s[pos + wrapper.len()..]) {
                s = format!("{}{}{}", &s[..pos], arg, rest);
                continue;
            }
            break;
        }
    }

    let replacements = [
        ("\\varepsilon", "ε"),
        ("\\epsilon", "ϵ"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\gamma", "γ"),
        ("\\delta", "δ"),
        ("\\theta", "θ"),
        ("\\lambda", "λ"),
        ("\\mu", "μ"),
        ("\\pi", "π"),
        ("\\rho", "ρ"),
        ("\\sigma", "σ"),
        ("\\tau", "τ"),
        ("\\phi", "φ"),
        ("\\omega", "ω"),
        ("\\Gamma", "Γ"),
        ("\\Delta", "Δ"),
        ("\\Theta", "Θ"),
        ("\\Lambda", "Λ"),
        ("\\Sigma", "Σ"),
        ("\\Omega", "Ω"),
        ("\\infty", "∞"),
        ("\\nabla", "∇"),
        ("\\partial", "∂"),
        ("\\sum", "∑"),
        ("\\prod", "∏"),
        ("\\int", "∫"),
        ("\\cdot", "·"),
        ("\\times", "×"),
        ("\\pm", "±"),
        ("\\leq", "≤"),
        ("\\geq", "≥"),
        ("\\neq", "≠"),
        ("\\approx", "≈"),
        ("\\equiv", "≡"),
        ("\\Rightarrow", "⇒"),
        ("\\rightarrow", "→"),
        ("\\to", "→"),
        ("\\in", "∈"),
        ("\\subset", "⊂"),
        ("\\forall", "∀"),
        ("\\exists", "∃"),
        ("\\,", " "),
        ("\\;", " "),
        ("\\quad", "  "),
    ];
    for (cmd, sym) in replacements {
        s = s.replace(cmd, sym);
    }

    s = replace_scripts(&s);
    s.replace('{', "").replace('}', "")
}

pub fn format_math_pdf_ascii(latex: &str) -> String {
    let mut s = latex.trim().to_string();
    while let Some(pos) = s.find("\\frac") {
        if let Some((num, after_num)) = take_brace_group(&s[pos + 5..]) {
            if let Some((den, rest)) = take_brace_group(after_num) {
                s = format!("{}({})/({}){}", &s[..pos], num.trim(), den.trim(), rest);
                continue;
            }
        }
        break;
    }
    while let Some(pos) = s.find("\\sqrt") {
        if let Some((arg, rest)) = take_brace_group(&s[pos + 5..]) {
            s = format!("{}sqrt({}){}", &s[..pos], arg.trim(), rest);
            continue;
        }
        break;
    }
    for wrapper in ["\\mathbf", "\\mathrm", "\\mathit", "\\mathcal", "\\text"] {
        while let Some(pos) = s.find(wrapper) {
            if let Some((arg, rest)) = take_brace_group(&s[pos + wrapper.len()..]) {
                s = format!("{}{}{}", &s[..pos], arg, rest);
                continue;
            }
            break;
        }
    }
    s.replace("\\cdot", "*")
        .replace("\\times", "x")
        .replace("\\pm", "+/-")
        .replace("\\leq", "<=")
        .replace("\\geq", ">=")
        .replace("\\neq", "!=")
        .replace("\\to", "->")
        .replace("\\,", " ")
        .replace('\\', "")
        .replace('{', "")
        .replace('}', "")
}

fn take_brace_group(input: &str) -> Option<(&str, &str)> {
    let trimmed = input.trim_start();
    if !trimmed.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in trimmed.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&trimmed[1..idx], &trimmed[idx + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn replace_scripts(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '^' {
            if let Some(&next) = chars.peek() {
                if let Some(sup) = to_superscript(next) {
                    chars.next();
                    out.push(sup);
                    continue;
                }
            }
        } else if ch == '_' {
            if let Some(&next) = chars.peek() {
                if let Some(sub) = to_subscript(next) {
                    chars.next();
                    out.push(sub);
                    continue;
                }
            }
        }
        out.push(ch);
    }
    out
}

fn to_superscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰', '1' => '¹', '2' => '²', '3' => '³', '4' => '⁴',
        '5' => '⁵', '6' => '⁶', '7' => '⁷', '8' => '⁸', '9' => '⁹',
        '+' => '⁺', '-' => '⁻', 'n' => 'ⁿ', 'i' => 'ⁱ',
        _ => return None,
    })
}

fn to_subscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '₀', '1' => '₁', '2' => '₂', '3' => '₃', '4' => '₄',
        '5' => '₅', '6' => '₆', '7' => '₇', '8' => '₈', '9' => '₉',
        '+' => '₊', '-' => '₋', 'i' => 'ᵢ', 'n' => 'ₙ',
        _ => return None,
    })
}
