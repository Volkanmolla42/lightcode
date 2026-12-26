use std::fs;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use regex::RegexBuilder;

use crate::model::{FileEntry, SearchMatch};

const MAX_FILE_READ_BYTES: u64 = 4 * 1024 * 1024;
const MAX_SEARCH_RESULTS: usize = 600;
const MAX_QUICK_OPEN_FILES: usize = 15_000;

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

#[derive(Debug, Clone)]
pub struct SearchQuery {
    pub query: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub use_regex: bool,
    pub include_glob: String,
    pub exclude_glob: String,
}

pub fn search_workspace(
    root: &Path,
    params: &SearchQuery,
) -> (Vec<SearchMatch>, bool, Option<String>) {
    let regex = match build_search_regex(
        &params.query,
        params.case_sensitive,
        params.whole_word,
        params.use_regex,
    ) {
        Ok(Some(r)) => r,
        Ok(None) => return (Vec::new(), false, None),
        Err(e) => return (Vec::new(), false, Some(e)),
    };

    let includes = parse_filter_list(&params.include_glob);
    let excludes = parse_filter_list(&params.exclude_glob);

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
        let rel_path = to_rel_slash(root, path);

        if !includes.is_empty() && !includes.iter().any(|p| glob_matches(p, &rel_path)) {
            continue;
        }
        if excludes.iter().any(|p| glob_matches(p, &rel_path)) {
            continue;
        }

        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.len() > MAX_FILE_READ_BYTES {
            continue;
        }
        let Ok(bytes) = fs::read(path) else {
            continue;
        };
        if bytes.iter().take(2048).any(|&b| b == 0) {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };

        for (idx, line) in text.lines().enumerate() {
            if regex.is_match(line) {
                matches.push(SearchMatch {
                    path: path.to_path_buf(),
                    rel_path: rel_path.clone(),
                    line_number: idx + 1,
                    line_text: line.chars().take(240).collect(),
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

pub fn replace_in_files(
    files: &[PathBuf],
    params: &SearchQuery,
    replacement: &str,
    preserve_case: bool,
) -> Result<(usize, usize), String> {
    let Some(regex) = build_search_regex(
        &params.query,
        params.case_sensitive,
        params.whole_word,
        params.use_regex,
    )?
    else {
        return Ok((0, 0));
    };

    let mut files_changed = 0usize;
    let mut total_replacements = 0usize;

    for path in files {
        let Ok(text) = read_text_file(path) else {
            continue;
        };
        let mut count_in_file = 0usize;
        let replaced = regex.replace_all(&text, |caps: &regex::Captures<'_>| {
            count_in_file += 1;
            if preserve_case {
                apply_case_like(&caps[0], replacement)
            } else {
                replacement.to_string()
            }
        });
        if count_in_file > 0 {
            save_text_file(path, &replaced)?;
            files_changed += 1;
            total_replacements += count_in_file;
        }
    }

    Ok((files_changed, total_replacements))
}

pub fn read_text_file(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read metadata: {e}"))?;
    if meta.len() > MAX_FILE_READ_BYTES {
        return Err(format!(
            "File is too large ({:.1} MB, limit 4.0 MB).",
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

pub fn create_file(parent_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("File name cannot be empty.".to_string());
    }
    let target = parent_dir.join(trimmed);
    if target.exists() {
        return Err(format!("Already exists: {trimmed}"));
    }
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create folder: {e}"))?;
    }
    fs::write(&target, "").map_err(|e| format!("Cannot create file: {e}"))?;
    Ok(target)
}

pub fn create_folder(parent_dir: &Path, name: &str) -> Result<PathBuf, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Folder name cannot be empty.".to_string());
    }
    let target = parent_dir.join(trimmed);
    if target.exists() {
        return Err(format!("Already exists: {trimmed}"));
    }
    fs::create_dir_all(&target).map_err(|e| format!("Cannot create folder: {e}"))?;
    Ok(target)
}

pub fn rename_entry(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err("Name cannot be empty.".to_string());
    }
    let Some(parent) = path.parent() else {
        return Err("Cannot rename root path.".to_string());
    };
    let target = parent.join(trimmed);
    if target == path {
        return Ok(target);
    }
    if target.exists() {
        return Err(format!("Already exists: {trimmed}"));
    }
    fs::rename(path, &target).map_err(|e| format!("Rename failed: {e}"))?;
    Ok(target)
}

pub fn delete_entry(path: &Path, is_dir: bool) -> Result<(), String> {
    if is_dir {
        fs::remove_dir_all(path).map_err(|e| format!("Delete folder failed: {e}"))
    } else {
        fs::remove_file(path).map_err(|e| format!("Delete file failed: {e}"))
    }
}

pub fn reveal_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}

pub fn to_rel_slash(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn build_search_regex(
    query: &str,
    case_sensitive: bool,
    whole_word: bool,
    use_regex: bool,
) -> Result<Option<regex::Regex>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let core = if use_regex {
        trimmed.to_string()
    } else {
        regex::escape(trimmed)
    };
    let pattern = if whole_word {
        format!(r"\b(?:{core})\b")
    } else {
        core
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(!case_sensitive)
        .build()
        .map(Some)
        .map_err(|e| format!("Invalid regex: {e}"))
}

fn parse_filter_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().replace('\\', "/").to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

fn glob_matches(pattern: &str, rel_path: &str) -> bool {
    let p = pattern.trim_start_matches("./");
    let target = rel_path.to_lowercase();
    let filename = target.rsplit('/').next().unwrap_or(&target);
    if !p.contains('*') && !p.contains('?') {
        return target.contains(p) || filename == p;
    }
    wildcard_match(p, &target) || (!p.contains('/') && wildcard_match(p, filename))
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(s) = star_idx {
            pi = s + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn apply_case_like(source: &str, replacement: &str) -> String {
    if source.chars().all(|c| !c.is_alphabetic() || c.is_uppercase()) {
        replacement.to_uppercase()
    } else if source.chars().all(|c| !c.is_alphabetic() || c.is_lowercase()) {
        replacement.to_lowercase()
    } else if source.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        let mut chars = replacement.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => String::new(),
        }
    } else {
        replacement.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_ranks_exact_filename_higher() {
        let exact = fuzzy_match("app.rs", "src/app.rs").unwrap();
        let loose = fuzzy_match("app.rs", "src/ui/app_parser.rs").unwrap();
        assert!(exact > loose);
        assert!(fuzzy_match("zzz", "src/app.rs").is_none());
    }

    #[test]
    fn glob_matches_extensions_and_paths() {
        assert!(glob_matches("*.rs", "src/ui/editor.rs"));
        assert!(!glob_matches("*.ts", "src/ui/editor.rs"));
        assert!(glob_matches("src/*", "src/main.rs"));
    }

    #[test]
    fn preserve_case_handles_upper_lower_title() {
        assert_eq!(apply_case_like("HELLO", "world"), "WORLD");
        assert_eq!(apply_case_like("hello", "WORLD"), "world");
        assert_eq!(apply_case_like("Hello", "world"), "World");
    }
}
