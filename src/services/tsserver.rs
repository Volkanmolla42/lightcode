use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{json, Value};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone)]
pub struct TsDiagnostic {
    pub line: usize,
    pub col: usize,
    pub message: String,
    pub code: u64,
    pub is_warning: bool,
}

#[derive(Debug, Clone)]
pub struct TsHoverInfo {
    pub file_key: String,
    pub line: usize,
    pub col: usize,
    pub display_string: String,
    pub documentation: String,
}

#[derive(Debug, Clone)]
pub struct TsLocation {
    pub file: PathBuf,
    pub line: usize,
    #[allow(dead_code)]
    pub col: usize,
}

#[derive(Debug, Clone)]
pub struct TsReference {
    pub file: PathBuf,
    pub line: usize,
    #[allow(dead_code)]
    pub col: usize,
    pub line_text: String,
}

#[derive(Debug, Clone)]
enum PendingRequest {
    QuickInfo {
        file_key: String,
        line: usize,
        col: usize,
    },
    Definition,
    References,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TsServerState {
    Idle,
    Running,
    NotInstalled,
    Error(String),
}

/// Non-blocking TypeScript Language Server (`tsserver`) client over stdio.
pub struct TsServerClient {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    seq: u64,
    root: Option<PathBuf>,
    pub state: Arc<Mutex<TsServerState>>,
    pub diagnostics: Arc<Mutex<HashMap<String, Vec<TsDiagnostic>>>>,
    pending: Arc<Mutex<HashMap<u64, PendingRequest>>>,
    latest_hover: Arc<Mutex<Option<TsHoverInfo>>>,
    pending_jump: Arc<Mutex<Option<TsLocation>>>,
    references: Arc<Mutex<Vec<TsReference>>>,
    references_symbol: Arc<Mutex<String>>,
    references_updated: Arc<Mutex<bool>>,
}

impl TsServerClient {
    pub fn new() -> Self {
        Self {
            child: None,
            stdin: None,
            seq: 1,
            root: None,
            state: Arc::new(Mutex::new(TsServerState::Idle)),
            diagnostics: Arc::new(Mutex::new(HashMap::new())),
            pending: Arc::new(Mutex::new(HashMap::new())),
            latest_hover: Arc::new(Mutex::new(None)),
            pending_jump: Arc::new(Mutex::new(None)),
            references: Arc::new(Mutex::new(Vec::new())),
            references_symbol: Arc::new(Mutex::new(String::new())),
            references_updated: Arc::new(Mutex::new(false)),
        }
    }

    pub fn is_ts_js_file(path: &Path) -> bool {
        matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .as_deref(),
            Some("ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs")
        )
    }

    pub fn ensure_started(&mut self, workspace_root: &Path, ctx: egui::Context) {
        if self.root.as_deref() == Some(workspace_root) && self.child.is_some() {
            return;
        }
        self.stop();
        self.root = Some(workspace_root.to_path_buf());

        let Some(tsserver_js) = find_tsserver_js(workspace_root) else {
            if let Ok(mut s) = self.state.lock() {
                *s = TsServerState::NotInstalled;
            }
            return;
        };

        let mut cmd = Command::new("node");
        cmd.arg(&tsserver_js)
            .current_dir(workspace_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        match cmd.spawn() {
            Ok(mut child) => {
                let stdout = child.stdout.take();
                let stdin = child.stdin.take();

                if let Ok(mut s) = self.state.lock() {
                    *s = TsServerState::Running;
                }
                if let Ok(mut d) = self.diagnostics.lock() {
                    d.clear();
                }

                if let Some(out) = stdout {
                    let diags = Arc::clone(&self.diagnostics);
                    let st = Arc::clone(&self.state);
                    let pending = Arc::clone(&self.pending);
                    let hover = Arc::clone(&self.latest_hover);
                    let jump = Arc::clone(&self.pending_jump);
                    let refs = Arc::clone(&self.references);
                    let ref_sym = Arc::clone(&self.references_symbol);
                    let ref_upd = Arc::clone(&self.references_updated);
                    thread::spawn(move || {
                        reader_loop(out, diags, st, pending, hover, jump, refs, ref_sym, ref_upd, ctx)
                    });
                }

                self.stdin = stdin;
                self.child = Some(child);
                self.seq = 1;
            }
            Err(e) => {
                if let Ok(mut s) = self.state.lock() {
                    *s = TsServerState::Error(format!("Failed to start node/tsserver: {e}"));
                }
            }
        }
    }

    pub fn open_or_update(&mut self, file: &Path, content: &str) {
        if self.stdin.is_none() || !Self::is_ts_js_file(file) {
            return;
        }
        let file_str = normalize_ts_path(file);
        let req_open = json!({
            "seq": self.next_seq(),
            "type": "request",
            "command": "open",
            "arguments": {
                "file": file_str,
                "fileContent": content
            }
        });
        self.send_json(&req_open);

        let req_err = json!({
            "seq": self.next_seq(),
            "type": "request",
            "command": "geterr",
            "arguments": {
                "delay": 120,
                "files": [file_str]
            }
        });
        self.send_json(&req_err);
    }

    pub fn request_quickinfo(&mut self, file: &Path, line: usize, col: usize) {
        if self.stdin.is_none() || !Self::is_ts_js_file(file) {
            return;
        }
        let file_str = normalize_ts_path(file);
        let seq = self.next_seq();
        if let Ok(mut p) = self.pending.lock() {
            p.insert(
                seq,
                PendingRequest::QuickInfo {
                    file_key: file_str.to_lowercase(),
                    line,
                    col,
                },
            );
        }
        let req = json!({
            "seq": seq,
            "type": "request",
            "command": "quickinfo",
            "arguments": {
                "file": file_str,
                "line": line,
                "offset": col
            }
        });
        self.send_json(&req);
    }

    pub fn request_definition(&mut self, file: &Path, line: usize, col: usize) {
        if self.stdin.is_none() || !Self::is_ts_js_file(file) {
            return;
        }
        let file_str = normalize_ts_path(file);
        let seq = self.next_seq();
        if let Ok(mut p) = self.pending.lock() {
            p.insert(seq, PendingRequest::Definition);
        }
        let req = json!({
            "seq": seq,
            "type": "request",
            "command": "definition",
            "arguments": {
                "file": file_str,
                "line": line,
                "offset": col
            }
        });
        self.send_json(&req);
    }

    pub fn hover_for(&self, file: &Path, line: usize, col: usize) -> Option<TsHoverInfo> {
        let key = normalize_ts_path(file).to_lowercase();
        let locked = self.latest_hover.lock().ok()?;
        let info = locked.as_ref()?;
        if info.file_key == key && info.line == line && info.col.abs_diff(col) <= 2 {
            Some(info.clone())
        } else {
            None
        }
    }

    pub fn clear_hover(&self) {
        if let Ok(mut h) = self.latest_hover.lock() {
            *h = None;
        }
    }

    pub fn request_references(&mut self, file: &Path, line: usize, col: usize) {
        if self.stdin.is_none() || !Self::is_ts_js_file(file) {
            return;
        }
        let file_str = normalize_ts_path(file);
        let seq = self.next_seq();
        if let Ok(mut p) = self.pending.lock() {
            p.insert(seq, PendingRequest::References);
        }
        let req = json!({
            "seq": seq,
            "type": "request",
            "command": "references",
            "arguments": {
                "file": file_str,
                "line": line,
                "offset": col
            }
        });
        self.send_json(&req);
    }

    pub fn take_references_updated(&self) -> bool {
        let Ok(mut flag) = self.references_updated.lock() else {
            return false;
        };
        if *flag {
            *flag = false;
            true
        } else {
            false
        }
    }

    pub fn references_list(&self) -> (String, Vec<TsReference>) {
        let sym = self
            .references_symbol
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let list = self
            .references
            .lock()
            .map(|r| r.clone())
            .unwrap_or_default();
        (sym, list)
    }

    pub fn take_pending_jump(&self) -> Option<TsLocation> {
        self.pending_jump.lock().ok()?.take()
    }

    pub fn close_file(&mut self, file: &Path) {
        if self.stdin.is_none() || !Self::is_ts_js_file(file) {
            return;
        }
        let file_str = normalize_ts_path(file);
        let req = json!({
            "seq": self.next_seq(),
            "type": "request",
            "command": "close",
            "arguments": { "file": file_str }
        });
        self.send_json(&req);
        if let Ok(mut map) = self.diagnostics.lock() {
            map.remove(&file_str.to_lowercase());
        }
    }

    pub fn diagnostics_for(&self, file: &Path) -> Vec<TsDiagnostic> {
        let key = normalize_ts_path(file).to_lowercase();
        self.diagnostics
            .lock()
            .ok()
            .and_then(|m| m.get(&key).cloned())
            .unwrap_or_default()
    }

    pub fn total_counts(&self) -> (usize, usize) {
        let Ok(map) = self.diagnostics.lock() else {
            return (0, 0);
        };
        let mut errors = 0;
        let mut warnings = 0;
        for list in map.values() {
            for d in list {
                if d.is_warning {
                    warnings += 1;
                } else {
                    errors += 1;
                }
            }
        }
        (errors, warnings)
    }

    pub fn status(&self) -> TsServerState {
        self.state
            .lock()
            .map(|s| s.clone())
            .unwrap_or(TsServerState::Idle)
    }

    pub fn stop(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.root = None;
        if let Ok(mut s) = self.state.lock() {
            *s = TsServerState::Idle;
        }
        if let Ok(mut d) = self.diagnostics.lock() {
            d.clear();
        }
        if let Ok(mut p) = self.pending.lock() {
            p.clear();
        }
        if let Ok(mut h) = self.latest_hover.lock() {
            *h = None;
        }
        if let Ok(mut j) = self.pending_jump.lock() {
            *j = None;
        }
        if let Ok(mut r) = self.references.lock() {
            r.clear();
        }
        if let Ok(mut s) = self.references_symbol.lock() {
            s.clear();
        }
        if let Ok(mut f) = self.references_updated.lock() {
            *f = false;
        }
    }

    fn next_seq(&mut self) -> u64 {
        let s = self.seq;
        self.seq += 1;
        s
    }

    fn send_json(&mut self, value: &Value) {
        if let Some(stdin) = &mut self.stdin {
            if let Ok(line) = serde_json::to_string(value) {
                let _ = stdin.write_all(line.as_bytes());
                let _ = stdin.write_all(b"\n");
                let _ = stdin.flush();
            }
        }
    }
}

impl Drop for TsServerClient {
    fn drop(&mut self) {
        self.stop();
    }
}

fn find_tsserver_js(workspace_root: &Path) -> Option<PathBuf> {
    let local = workspace_root
        .join("node_modules")
        .join("typescript")
        .join("lib")
        .join("tsserver.js");
    if local.is_file() {
        return Some(local);
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let global_npm = PathBuf::from(appdata)
            .join("npm")
            .join("node_modules")
            .join("typescript")
            .join("lib")
            .join("tsserver.js");
        if global_npm.is_file() {
            return Some(global_npm);
        }
    }
    None
}

fn normalize_ts_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn reader_loop<R: Read>(
    reader: R,
    diagnostics: Arc<Mutex<HashMap<String, Vec<TsDiagnostic>>>>,
    state: Arc<Mutex<TsServerState>>,
    pending: Arc<Mutex<HashMap<u64, PendingRequest>>>,
    latest_hover: Arc<Mutex<Option<TsHoverInfo>>>,
    pending_jump: Arc<Mutex<Option<TsLocation>>>,
    references: Arc<Mutex<Vec<TsReference>>>,
    references_symbol: Arc<Mutex<String>>,
    references_updated: Arc<Mutex<bool>>,
    ctx: egui::Context,
) {
    let mut buf = BufReader::new(reader);
    let mut header = String::new();

    loop {
        header.clear();
        let Ok(n) = buf.read_line(&mut header) else {
            break;
        };
        if n == 0 {
            break;
        }

        let Some(len_str) = header
            .trim()
            .strip_prefix("Content-Length:")
            .map(str::trim)
        else {
            continue;
        };
        let Ok(content_len) = len_str.parse::<usize>() else {
            continue;
        };

        loop {
            header.clear();
            if buf.read_line(&mut header).unwrap_or(0) == 0 || header.trim().is_empty() {
                break;
            }
        }

        let mut payload = vec![0u8; content_len];
        if buf.read_exact(&mut payload).is_err() {
            break;
        }

        if let Ok(msg) = serde_json::from_slice::<Value>(&payload) {
            handle_tsserver_message(
                &msg,
                &diagnostics,
                &pending,
                &latest_hover,
                &pending_jump,
                &references,
                &references_symbol,
                &references_updated,
            );
            ctx.request_repaint();
        }
    }

    if let Ok(mut s) = state.lock() {
        if *s == TsServerState::Running {
            *s = TsServerState::Idle;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_tsserver_message(
    msg: &Value,
    diagnostics: &Arc<Mutex<HashMap<String, Vec<TsDiagnostic>>>>,
    pending: &Arc<Mutex<HashMap<u64, PendingRequest>>>,
    latest_hover: &Arc<Mutex<Option<TsHoverInfo>>>,
    pending_jump: &Arc<Mutex<Option<TsLocation>>>,
    references: &Arc<Mutex<Vec<TsReference>>>,
    references_symbol: &Arc<Mutex<String>>,
    references_updated: &Arc<Mutex<bool>>,
) {
    match msg.get("type").and_then(Value::as_str) {
        Some("event") => handle_event(msg, diagnostics),
        Some("response") => handle_response(
            msg,
            pending,
            latest_hover,
            pending_jump,
            references,
            references_symbol,
            references_updated,
        ),
        _ => {}
    }
}

fn handle_event(msg: &Value, diagnostics: &Arc<Mutex<HashMap<String, Vec<TsDiagnostic>>>>) {
    let event = msg.get("event").and_then(Value::as_str).unwrap_or("");
    if event != "semanticDiag" && event != "syntaxDiag" {
        return;
    }
    let Some(body) = msg.get("body") else {
        return;
    };
    let Some(file) = body.get("file").and_then(Value::as_str) else {
        return;
    };
    let key = file.replace('\\', "/").to_lowercase();

    let mut parsed = Vec::new();
    if let Some(arr) = body.get("diagnostics").and_then(Value::as_array) {
        for item in arr {
            let line = item
                .pointer("/start/line")
                .and_then(Value::as_u64)
                .unwrap_or(1) as usize;
            let col = item
                .pointer("/start/offset")
                .and_then(Value::as_u64)
                .unwrap_or(1) as usize;
            let message = item
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("TypeScript diagnostic")
                .to_string();
            let code = item.get("code").and_then(Value::as_u64).unwrap_or(0);
            let is_warning = item.get("category").and_then(Value::as_str) == Some("warning");
            parsed.push(TsDiagnostic {
                line,
                col,
                message,
                code,
                is_warning,
            });
        }
    }

    if let Ok(mut map) = diagnostics.lock() {
        if event == "syntaxDiag" {
            map.insert(key, parsed);
        } else {
            let entry = map.entry(key).or_default();
            entry.extend(parsed);
        }
    }
}

fn handle_response(
    msg: &Value,
    pending: &Arc<Mutex<HashMap<u64, PendingRequest>>>,
    latest_hover: &Arc<Mutex<Option<TsHoverInfo>>>,
    pending_jump: &Arc<Mutex<Option<TsLocation>>>,
    references: &Arc<Mutex<Vec<TsReference>>>,
    references_symbol: &Arc<Mutex<String>>,
    references_updated: &Arc<Mutex<bool>>,
) {
    let Some(req_seq) = msg.get("request_seq").and_then(Value::as_u64) else {
        return;
    };
    let req = pending.lock().ok().and_then(|mut map| map.remove(&req_seq));
    let Some(req) = req else {
        return;
    };
    let success = msg.get("success").and_then(Value::as_bool).unwrap_or(false);

    match req {
        PendingRequest::QuickInfo {
            file_key,
            line,
            col,
        } => {
            if !success {
                if let Ok(mut h) = latest_hover.lock() {
                    *h = None;
                }
                return;
            }
            let Some(body) = msg.get("body") else {
                return;
            };
            let display_string = body
                .get("displayString")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let documentation = extract_doc_string(body.get("documentation"));
            if display_string.is_empty() && documentation.is_empty() {
                if let Ok(mut h) = latest_hover.lock() {
                    *h = None;
                }
                return;
            }
            if let Ok(mut h) = latest_hover.lock() {
                *h = Some(TsHoverInfo {
                    file_key,
                    line,
                    col,
                    display_string,
                    documentation,
                });
            }
        }
        PendingRequest::Definition => {
            if !success {
                return;
            }
            let Some(first) = msg
                .get("body")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
            else {
                return;
            };
            let Some(file) = first.get("file").and_then(Value::as_str) else {
                return;
            };
            let line = first
                .pointer("/start/line")
                .and_then(Value::as_u64)
                .unwrap_or(1) as usize;
            let col = first
                .pointer("/start/offset")
                .and_then(Value::as_u64)
                .unwrap_or(1) as usize;
            if let Ok(mut j) = pending_jump.lock() {
                *j = Some(TsLocation {
                    file: PathBuf::from(file),
                    line,
                    col,
                });
            }
        }
        PendingRequest::References => {
            let mut list = Vec::new();
            let mut symbol = String::new();
            if success {
                if let Some(body) = msg.get("body") {
                    symbol = body
                        .get("symbolName")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    if let Some(refs) = body.get("refs").and_then(Value::as_array) {
                        for item in refs {
                            let Some(file) = item.get("file").and_then(Value::as_str) else {
                                continue;
                            };
                            let line = item
                                .pointer("/start/line")
                                .and_then(Value::as_u64)
                                .unwrap_or(1) as usize;
                            let col = item
                                .pointer("/start/offset")
                                .and_then(Value::as_u64)
                                .unwrap_or(1) as usize;
                            let line_text = item
                                .get("lineText")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            list.push(TsReference {
                                file: PathBuf::from(file),
                                line,
                                col,
                                line_text,
                            });
                        }
                    }
                }
            }
            if let Ok(mut r) = references.lock() {
                *r = list;
            }
            if let Ok(mut s) = references_symbol.lock() {
                *s = symbol;
            }
            if let Ok(mut f) = references_updated.lock() {
                *f = true;
            }
        }
    }
}

fn extract_doc_string(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<String>()
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semantic_diag_event() {
        let map = Arc::new(Mutex::new(HashMap::new()));
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let hover = Arc::new(Mutex::new(None));
        let jump = Arc::new(Mutex::new(None));
        let refs = Arc::new(Mutex::new(Vec::new()));
        let ref_sym = Arc::new(Mutex::new(String::new()));
        let ref_upd = Arc::new(Mutex::new(false));
        let event = json!({
            "type": "event",
            "event": "semanticDiag",
            "body": {
                "file": "C:/proj/src/app.ts",
                "diagnostics": [{
                    "start": { "line": 4, "offset": 7 },
                    "text": "Type 'number' is not assignable to type 'string'.",
                    "code": 2322,
                    "category": "error"
                }]
            }
        });
        handle_tsserver_message(&event, &map, &pending, &hover, &jump, &refs, &ref_sym, &ref_upd);
        let locked = map.lock().unwrap();
        let diags = locked.get("c:/proj/src/app.ts").unwrap();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].line, 4);
        assert_eq!(diags[0].code, 2322);
        assert!(!diags[0].is_warning);
    }

    #[test]
    fn parses_quickinfo_definition_and_references_responses() {
        let map = Arc::new(Mutex::new(HashMap::new()));
        let pending = Arc::new(Mutex::new(HashMap::new()));
        let hover = Arc::new(Mutex::new(None));
        let jump = Arc::new(Mutex::new(None));
        let refs = Arc::new(Mutex::new(Vec::new()));
        let ref_sym = Arc::new(Mutex::new(String::new()));
        let ref_upd = Arc::new(Mutex::new(false));

        pending.lock().unwrap().insert(
            10,
            PendingRequest::QuickInfo {
                file_key: "c:/proj/a.ts".to_string(),
                line: 2,
                col: 7,
            },
        );
        let qi = json!({
            "type": "response",
            "request_seq": 10,
            "success": true,
            "body": {
                "displayString": "const count: number",
                "documentation": "Total items"
            }
        });
        handle_tsserver_message(&qi, &map, &pending, &hover, &jump, &refs, &ref_sym, &ref_upd);
        let h = hover.lock().unwrap().clone().unwrap();
        assert_eq!(h.display_string, "const count: number");
        assert_eq!(h.documentation, "Total items");

        pending.lock().unwrap().insert(11, PendingRequest::Definition);
        let def = json!({
            "type": "response",
            "request_seq": 11,
            "success": true,
            "body": [{
                "file": "C:/proj/types.ts",
                "start": { "line": 15, "offset": 1 }
            }]
        });
        handle_tsserver_message(&def, &map, &pending, &hover, &jump, &refs, &ref_sym, &ref_upd);
        let loc = jump.lock().unwrap().clone().unwrap();
        assert_eq!(loc.file, PathBuf::from("C:/proj/types.ts"));
        assert_eq!(loc.line, 15);

        pending.lock().unwrap().insert(12, PendingRequest::References);
        let ref_msg = json!({
            "type": "response",
            "request_seq": 12,
            "success": true,
            "body": {
                "symbolName": "myHelper",
                "refs": [{
                    "file": "C:/proj/a.ts",
                    "start": { "line": 8, "offset": 12 },
                    "lineText": "  return myHelper(x);"
                }]
            }
        });
        handle_tsserver_message(&ref_msg, &map, &pending, &hover, &jump, &refs, &ref_sym, &ref_upd);
        assert!(*ref_upd.lock().unwrap());
        assert_eq!(*ref_sym.lock().unwrap(), "myHelper");
        assert_eq!(refs.lock().unwrap().len(), 1);
        assert_eq!(refs.lock().unwrap()[0].line, 8);
    }
}
