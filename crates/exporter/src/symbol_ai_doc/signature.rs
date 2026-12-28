use csg_core::Language;

use super::ParsedParam;

pub(super) fn parse_signature_io(sig: &str, lang: Language) -> (Vec<ParsedParam>, Option<String>) {
    let chars: Vec<char> = sig.chars().collect();
    // Find first '(' that belongs to the parameter list
    let Some(open_paren) = chars.iter().position(|&c| c == '(') else {
        return (vec![], None);
    };
    let Some(close_paren) = find_matching_paren(&chars, open_paren) else {
        return (vec![], None);
    };

    let params_str: String = chars[open_paren + 1..close_paren].iter().collect();
    let raw_params = split_top_level(&params_str, ',');
    let mut params = Vec::new();
    for raw in raw_params {
        let p = raw.trim();
        if p.is_empty() {
            continue;
        }
        params.push(parse_single_param(p, lang));
    }

    let after: String = chars[close_paren + 1..].iter().collect();
    let return_type = extract_return_type(after.trim(), lang);

    (params, return_type)
}

fn find_matching_paren(chars: &[char], open_idx: usize) -> Option<usize> {
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut in_str: Option<char> = None;
    let mut escape = false;

    for (i, &ch) in chars.iter().enumerate().skip(open_idx) {
        if escape {
            escape = false;
            continue;
        }
        if let Some(quote) = in_str {
            if ch == '\\' {
                escape = true;
            } else if ch == quote {
                in_str = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' | '`' => in_str = Some(ch),
            '(' => paren += 1,
            ')' => {
                paren -= 1;
                if paren == 0 {
                    return Some(i);
                }
            }
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            _ => {}
        }
        let _ = (angle, bracket, brace);
    }
    None
}

fn split_top_level(input: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut in_str: Option<char> = None;
    let mut escape = false;

    for ch in input.chars() {
        if escape {
            escape = false;
            current.push(ch);
            continue;
        }
        if let Some(quote) = in_str {
            if ch == '\\' {
                escape = true;
            } else if ch == quote {
                in_str = None;
            }
            current.push(ch);
            continue;
        }
        match ch {
            '"' | '`' => in_str = Some(ch),
            '\'' => in_str = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '<' => angle += 1,
            '>' => {
                if !current.ends_with('-') && !current.ends_with('=') {
                    angle = (angle - 1).max(0);
                }
            }
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            c if c == sep && paren == 0 && angle == 0 && bracket == 0 && brace == 0 => {
                out.push(current.trim().to_string());
                current.clear();
                continue;
            }
            _ => {}
        }
        current.push(ch);
    }

    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn parse_single_param(raw: &str, lang: Language) -> ParsedParam {
    let trimmed = raw.trim();
    if lang == Language::Rust {
        if trimmed == "self" || trimmed == "&self" || trimmed == "&mut self" || trimmed == "mut self"
        {
            return ParsedParam {
                name: trimmed.to_string(),
                param_type: "Self".to_string(),
                optional_or_default: String::new(),
            };
        }
    }

    // Split on top-level '=' for default value (TS/JS)
    let (before_default, default_val) = match find_top_level_char(trimmed, '=') {
        Some(idx) => {
            // Avoid splitting on '=>'
            if trimmed[idx..].starts_with("=>") {
                (trimmed, None)
            } else {
                (trimmed[..idx].trim(), Some(trimmed[idx + 1..].trim()))
            }
        }
        None => (trimmed, None),
    };

    // Split on top-level ':' for type annotation
    let (raw_name, raw_type) = match find_top_level_char(before_default, ':') {
        Some(idx) => (
            before_default[..idx].trim(),
            before_default[idx + 1..].trim(),
        ),
        None => (before_default, "inferred"),
    };

    let (name, is_optional) = if let Some(stripped) = raw_name.strip_suffix('?') {
        (stripped.trim().to_string(), true)
    } else {
        (raw_name.to_string(), false)
    };

    let optional_or_default = match (is_optional, default_val) {
        (true, Some(d)) => format!("optional (default: `{d}`)"),
        (true, None) => "optional".to_string(),
        (false, Some(d)) => format!("default: `{d}`"),
        (false, None) => String::new(),
    };

    ParsedParam {
        name,
        param_type: normalize_whitespace(raw_type),
        optional_or_default,
    }
}

fn find_top_level_char(input: &str, target: char) -> Option<usize> {
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut in_str: Option<char> = None;
    let mut escape = false;

    for (i, ch) in input.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if let Some(quote) = in_str {
            if ch == '\\' {
                escape = true;
            } else if ch == quote {
                in_str = None;
            }
            continue;
        }
        match ch {
            '"' | '`' => in_str = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '<' => angle += 1,
            '>' => angle = (angle - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            c if c == target && paren == 0 && angle == 0 && bracket == 0 && brace == 0 => {
                return Some(i);
            }
            _ => {}
        }
    }
    None
}

fn extract_return_type(after_params: &str, lang: Language) -> Option<String> {
    if after_params.is_empty() {
        return None;
    }

    let raw = if lang == Language::Rust {
        let idx = after_params.find("->")?;
        let rest = after_params[idx + 2..].trim();
        let end = rest
            .find(" where")
            .or_else(|| rest.find('{'))
            .or_else(|| rest.find(';'))
            .unwrap_or(rest.len());
        rest[..end].trim()
    } else {
        let stripped = after_params.strip_prefix(':')?;
        let rest = stripped.trim();
        // Cut at top-level '{' (body start if not preceded by type op), '=>', or ';'
        let end = find_ts_return_type_end(rest);
        rest[..end].trim()
    };

    if raw.is_empty() {
        None
    } else {
        Some(normalize_whitespace(raw))
    }
}

fn find_ts_return_type_end(s: &str) -> usize {
    let mut paren = 0i32;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut prev_non_ws = '\0';

    for (i, ch) in s.char_indices() {
        match ch {
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '<' => angle += 1,
            '>' => {
                if prev_non_ws == '=' && paren == 0 && bracket == 0 && brace == 0 {
                    return i.saturating_sub(1);
                }
                if angle > 0 {
                    angle -= 1;
                }
            }
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            '{' => {
                if paren == 0 && angle == 0 && bracket == 0 && brace == 0 {
                    let is_type_op = matches!(prev_non_ws, ':' | '|' | '&' | '=' | ',' | '<');
                    if !is_type_op {
                        return i;
                    }
                }
                brace += 1;
            }
            '}' => brace = (brace - 1).max(0),
            ';' if paren == 0 && angle == 0 && bracket == 0 && brace == 0 => return i,
            _ => {}
        }
        if !ch.is_whitespace() {
            prev_non_ws = ch;
        }
    }
    s.len()
}

fn normalize_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
