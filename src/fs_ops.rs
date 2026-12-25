use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use regex::RegexBuilder;

use crate::types::{FileEntry, SearchMatch};

const MAX_FILE_READ_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SEARCH_RESULTS: usize = 500;
const MAX_QUICK_OPEN_FILES: usize = 15_000;

/// List immediate children of `dir`, skipping `.git` and sorting folders first.
pub fn list_dir_children(root: &Path, dir: &Path) -> Vec<FileEntry> {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in read_dir.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name == ".git" {
            continue;
        }
        let rel_path = to_rel_slash(root, &path);
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        let item = FileEntry {
            path,
            rel_path,
            name,
            is_dir,
        };
        if is_dir {
            dirs.push(item);
        } else {
            files.push(item);
        }
    }

    dirs.sort_by_key(|e| e.name.to_lowercase());
    files.sort_by_key(|e| e.name.to_lowercase());
    dirs.extend(files);
    dirs
}

/// Walk workspace respecting `.gitignore` for `Ctrl+P` quick open.
pub fn collect_workspace_files(root: &Path) -> Vec<FileEntry> {
    let mut results = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .filter_entry(|e| e.file_name() != ".git" && e.file_name() != "node_modules")
        .build();

    for entry in walker.flatten() {
        if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            let path = entry.path().to_path_buf();
            let rel_path = to_rel_slash(root, &path);
            let name = entry.file_name().to_string_lossy().to_string();
            results.push(FileEntry {
                path,
                rel_path,
                name,
                is_dir: false,
            });
            if results.len() >= MAX_QUICK_OPEN_FILES {
                break;
            }
        }
    }

    results.sort_by_key(|e| e.rel_path.to_lowercase());
    results
}

/// Simple fuzzy scorer for `Ctrl+P`. Returns `Some(score)` if query matches (higher is better).
pub fn fuzzy_match(query: &str, candidate: &str) -> Option<i32> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Some(0);
    }
    let c = candidate.to_lowercase();

    if c.contains(&q) {
        let filename = c.rsplit('/').next().unwrap_or(&c);
        let bonus = if filename.contains(&q) { 200 } else { 0 };
        let exact = if filename == q { 500 } else { 0 };
        return Some(100 + bonus + exact - c.len() as i32);
    }

    let mut qi = q.chars().peekable();
    let mut score = 0i32;
    let mut last_match_idx: Option<usize> = None;

    for (idx, ch) in c.chars().enumerate() {
        if let Some(&target) = qi.peek() {
            if ch == target {
                score += 10;
                if let Some(prev) = last_match_idx {
                    if idx == prev + 1 {
                        score += 15;
                    }
                }
                if idx == 0 || c.as_bytes().get(idx.saturating_sub(1)) == Some(&b'/') {
                    score += 20;
                }
                last_match_idx = Some(idx);
                qi.next();
            }
        } else {
            break;
        }
    }

    if qi.peek().is_none() {
        Some(score - (c.len() as i32 / 2))
    } else {
        None
    }
}

/// Fast full-text search across workspace respecting `.gitignore`.
pub fn search_workspace(
    root: &Path,
    query: &str,
    case_sensitive: bool,
    use_regex: bool,
) -> (Vec<SearchMatch>, bool, Option<String>) {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return (Vec::new(), false, None);
    }

    let pattern = if use_regex {
        trimmed.to_string()
    } else {
        regex::escape(trimmed)
    };

    let regex = match RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
    {
        Ok(r) => r,
        Err(e) => return (Vec::new(), false, Some(format!("Invalid regex: {e}"))),
    };

    let mut matches = Vec::new();
    let mut truncated = false;

    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .git_exclude(true)
        .filter_entry(|e| e.file_name() != ".git" && e.file_name() != "node_modules")
        .build();

    'outer: for entry in walker.flatten() {
        if !entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.len() > MAX_FILE_READ_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        // Skip binary files quickly.
        if bytes.iter().take(2048).any(|&b| b == 0) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };

        let rel_path = to_rel_slash(root, path);
        for (idx, line) in text.lines().enumerate() {
            if regex.is_match(line) {
                matches.push(SearchMatch {
                    path: path.to_path_buf(),
                    rel_path: rel_path.clone(),
                    line_number: idx + 1,
                    line_text: line.chars().take(220).collect(),
                });
                if matches.len() >= MAX_SEARCH_RESULTS {
                    truncated = true;
                    break 'outer;
                }
            }
        }
    }

    (matches, truncated, None)
}

/// Read a UTF-8 text file safely, guarding against large/binary files.
pub fn read_text_file(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read metadata: {e}"))?;
    if meta.len() > MAX_FILE_READ_BYTES {
        return Err(format!(
            "File is too large to display ({:.1} MB, limit 4.0 MB).",
            meta.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    let bytes = fs::read(path).map_err(|e| format!("Cannot read file: {e}"))?;
    if bytes.iter().take(4096).any(|&b| b == 0) {
        return Err("Binary file preview is not supported.".to_string());
    }
    String::from_utf8(bytes).map_err(|_| "File is not valid UTF-8 text.".to_string())
}

pub fn save_text_file(path: &Path, content: &str) -> Result<(), String> {
    fs::write(path, content).map_err(|e| format!("Save failed: {e}"))
}

pub fn to_rel_slash(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[allow(dead_code)]
pub fn collect_expanded_set(paths: &[PathBuf]) -> HashSet<PathBuf> {
    paths.iter().cloned().collect()
}
