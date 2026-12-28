use std::collections::HashMap;
use std::fs;
use std::path::Path;

use csg_core::{FileNode, Language};

use super::MAX_SIGNATURE_LINES;

pub(super) struct SourceCache<'a> {
    root_path: &'a str,
    files: HashMap<String, Option<Vec<String>>>,
}

impl<'a> SourceCache<'a> {
    pub(super) fn new(root_path: &'a str) -> Self {
        Self {
            root_path,
            files: HashMap::new(),
        }
    }

    pub(super) fn get_lines(&mut self, file: &FileNode) -> Option<&[String]> {
        if !self.files.contains_key(&file.id) {
            let loaded = read_file_lines(file, self.root_path);
            self.files.insert(file.id.clone(), loaded);
        }
        self.files.get(&file.id).and_then(|v| v.as_deref())
    }
}

fn read_file_lines(file: &FileNode, root_path: &str) -> Option<Vec<String>> {
    let try_paths = [
        if file.abs_path.is_empty() {
            None
        } else {
            Some(Path::new(&file.abs_path).to_path_buf())
        },
        if root_path.is_empty() {
            None
        } else {
            Some(Path::new(root_path).join(&file.rel_path))
        },
    ];

    for path in try_paths.into_iter().flatten() {
        if let Ok(content) = fs::read_to_string(&path) {
            return Some(content.lines().map(|l| l.to_string()).collect());
        }
    }
    None
}

pub(super) fn full_path_for(file: &FileNode, root_path: &str) -> String {
    if !file.abs_path.is_empty() {
        file.abs_path.clone()
    } else if !root_path.is_empty() {
        Path::new(root_path)
            .join(&file.rel_path)
            .to_string_lossy()
            .into_owned()
    } else {
        file.rel_path.clone()
    }
}

pub(super) fn extract_span_snippet(
    file: &FileNode,
    start_line: usize,
    end_line: usize,
    max_lines: usize,
    cache: &mut SourceCache<'_>,
) -> Option<String> {
    let lines = cache.get_lines(file)?;
    if lines.is_empty() {
        return None;
    }
    let start_idx = start_line.saturating_sub(1).min(lines.len().saturating_sub(1));
    let end_idx = end_line.max(start_line).min(lines.len());
    let total = end_idx.saturating_sub(start_idx);
    if total == 0 {
        return None;
    }
    let take = total.min(max_lines);
    let mut out = lines[start_idx..start_idx + take].join("\n");
    if total > max_lines {
        out.push_str("\n// ... truncated");
    }
    Some(out)
}

pub(super) fn extract_doc_comment(lines: &[String], start_line: usize) -> Option<String> {
    if start_line <= 1 || lines.is_empty() {
        return None;
    }
    let mut idx = (start_line - 2).min(lines.len() - 1);
    let mut collected: Vec<String> = Vec::new();
    let mut in_block_comment = false;

    loop {
        let trimmed = lines[idx].trim();

        if in_block_comment {
            let cleaned = trimmed
                .trim_start_matches("/**")
                .trim_start_matches("/*")
                .trim_end_matches("*/")
                .trim_start_matches('*')
                .trim();
            if !cleaned.is_empty() {
                collected.push(cleaned.to_string());
            }
            if trimmed.starts_with("/**") || trimmed.starts_with("/*") {
                break;
            }
        } else if trimmed.starts_with("///") {
            collected.push(trimmed.trim_start_matches("///").trim().to_string());
        } else if trimmed.starts_with("//!") {
            collected.push(trimmed.trim_start_matches("//!").trim().to_string());
        } else if trimmed.ends_with("*/") {
            in_block_comment = true;
            let cleaned = trimmed
                .trim_start_matches("/**")
                .trim_start_matches("/*")
                .trim_end_matches("*/")
                .trim_start_matches('*')
                .trim();
            if !cleaned.is_empty() {
                collected.push(cleaned.to_string());
            }
            if trimmed.starts_with("/**") || trimmed.starts_with("/*") {
                break;
            }
        } else if trimmed.starts_with("#[") || trimmed.starts_with('@') {
            // Skip Rust attributes or TS decorators directly between doc comment and declaration
        } else {
            break;
        }

        if idx == 0 {
            break;
        }
        idx -= 1;
    }

    if collected.is_empty() {
        None
    } else {
        collected.reverse();
        Some(collected.join("\n"))
    }
}

pub(super) fn extract_full_signature(
    lines: &[String],
    start_line: usize,
    lang: Language,
) -> Option<String> {
    if start_line == 0 || lines.is_empty() {
        return None;
    }
    let start_idx = start_line.saturating_sub(1);
    if start_idx >= lines.len() {
        return None;
    }
    let end_idx = (start_idx + MAX_SIGNATURE_LINES).min(lines.len());
    let mut header = String::new();
    let mut paren_depth: i32 = 0;
    let mut angle_depth: i32 = 0;
    let mut bracket_depth: i32 = 0;
    let mut brace_depth: i32 = 0;
    let mut saw_paren = false;
    let mut prev_non_ws = '\0';

    let mut in_single = false;
    let mut in_double = false;
    let mut in_backtick = false;
    let mut escape = false;

    'outer: for (offset, line) in lines[start_idx..end_idx].iter().enumerate() {
        if offset > 0 {
            header.push('\n');
        }
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            if escape {
                escape = false;
                header.push(ch);
                i += 1;
                continue;
            }
            if in_single || in_double || in_backtick {
                if ch == '\\' {
                    escape = true;
                } else if (in_single && ch == '\'')
                    || (in_double && ch == '"')
                    || (in_backtick && ch == '`')
                {
                    in_single = false;
                    in_double = false;
                    in_backtick = false;
                }
                header.push(ch);
                i += 1;
                continue;
            }

            // Stop at line comment only when outside signature delimiters
            if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                break;
            }

            match ch {
                '\'' if lang != Language::Rust => in_single = true,
                '"' => in_double = true,
                '`' => in_backtick = true,
                '(' => {
                    paren_depth += 1;
                    saw_paren = true;
                }
                ')' => paren_depth = (paren_depth - 1).max(0),
                '<' => {
                    if prev_non_ws != ' ' || paren_depth > 0 || !saw_paren {
                        angle_depth += 1;
                    }
                }
                '>' => {
                    // Check for `=>` arrow function
                    if prev_non_ws == '='
                        && paren_depth == 0
                        && bracket_depth == 0
                        && brace_depth == 0
                    {
                        header.pop(); // remove '='
                        break 'outer;
                    }
                    // Check for `->` Rust return type arrow
                    if prev_non_ws == '-' {
                        // Do not decrement angle depth for `->`
                    } else if angle_depth > 0 {
                        angle_depth -= 1;
                    }
                }
                '[' => bracket_depth += 1,
                ']' => bracket_depth = (bracket_depth - 1).max(0),
                '{' => {
                    if paren_depth == 0 && angle_depth == 0 && bracket_depth == 0 && brace_depth == 0
                    {
                        let is_type_object = matches!(prev_non_ws, ':' | '|' | '&' | '=' | ',' | '<');
                        if !is_type_object {
                            break 'outer;
                        }
                    }
                    brace_depth += 1;
                }
                '}' => brace_depth = (brace_depth - 1).max(0),
                ';' => {
                    if paren_depth == 0 && angle_depth == 0 && bracket_depth == 0 && brace_depth == 0
                    {
                        break 'outer;
                    }
                }
                _ => {}
            }

            header.push(ch);
            if !ch.is_whitespace() {
                prev_non_ws = ch;
            }
            i += 1;
        }
    }

    let trimmed = header.trim().trim_end_matches('{').trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}
