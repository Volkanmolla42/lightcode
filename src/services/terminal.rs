use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use egui::Color32;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_TERMINAL_LINES: usize = 2000;
const CWD_MARKER: &str = "__LC_CWD__:";

#[derive(Debug, Clone)]
pub struct AnsiSpan {
    pub text: String,
    pub color: Color32,
}

#[derive(Debug, Clone)]
pub struct TerminalLine {
    pub spans: Vec<AnsiSpan>,
}

impl TerminalLine {
    pub fn plain(text: String, color: Color32) -> Self {
        Self {
            spans: vec![AnsiSpan { text, color }],
        }
    }

    pub fn prompt_cmd(cwd: &str, cmd: &str) -> Self {
        Self {
            spans: vec![
                AnsiSpan {
                    text: format!("PS {cwd}> "),
                    color: Color32::from_rgb(0xCC, 0xCC, 0xCC),
                },
                AnsiSpan {
                    text: cmd.to_string(),
                    color: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                },
            ],
        }
    }
}

pub struct TerminalSession {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    pub output_lines: Arc<Mutex<Vec<TerminalLine>>>,
    pub current_dir: Arc<Mutex<String>>,
    pub busy: Arc<Mutex<bool>>,
    pub input: String,
    pub history: Vec<String>,
    pub history_index: Option<usize>,
    pub running: bool,
    pub scroll_to_bottom: bool,
    initial_dir: PathBuf,
}

impl TerminalSession {
    pub fn new() -> Self {
        Self {
            child: None,
            stdin: None,
            output_lines: Arc::new(Mutex::new(Vec::new())),
            current_dir: Arc::new(Mutex::new(String::new())),
            busy: Arc::new(Mutex::new(false)),
            input: String::new(),
            history: Vec::new(),
            history_index: None,
            running: false,
            scroll_to_bottom: false,
            initial_dir: PathBuf::new(),
        }
    }

    pub fn start(&mut self, cwd: &Path, ctx: egui::Context) {
        self.stop();
        self.initial_dir = cwd.to_path_buf();

        let cwd_str = cwd.to_string_lossy().to_string();
        if let Ok(mut c) = self.current_dir.lock() {
            *c = cwd_str.clone();
        }
        if let Ok(mut b) = self.busy.lock() {
            *b = false;
        }

        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoLogo",
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "-",
        ])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        match cmd.spawn() {
            Ok(mut child) => {
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                let mut stdin = child.stdin.take();

                if let Some(s) = stdin.as_mut() {
                    let init = "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; if ($PSStyle) { $PSStyle.OutputRendering = 'Ansi' }\r\n";
                    let _ = s.write_all(init.as_bytes());
                    let _ = s.flush();
                }

                if let Ok(mut lines) = self.output_lines.lock() {
                    lines.clear();
                }

                if let Some(out) = stdout {
                    let buf = Arc::clone(&self.output_lines);
                    let cur = Arc::clone(&self.current_dir);
                    let busy = Arc::clone(&self.busy);
                    let ctx_out = ctx.clone();
                    thread::spawn(move || read_stdout(out, buf, cur, busy, ctx_out));
                }
                if let Some(err) = stderr {
                    let buf = Arc::clone(&self.output_lines);
                    let ctx_err = ctx;
                    thread::spawn(move || read_stderr(err, buf, ctx_err));
                }

                self.stdin = stdin;
                self.child = Some(child);
                self.running = true;
                self.scroll_to_bottom = true;
            }
            Err(e) => {
                if let Ok(mut lines) = self.output_lines.lock() {
                    lines.push(TerminalLine::plain(
                        format!("Failed to start PowerShell: {e}"),
                        Color32::from_rgb(0xF8, 0x51, 0x49),
                    ));
                }
                self.running = false;
            }
        }
    }

    pub fn cwd_display(&self) -> String {
        self.current_dir
            .lock()
            .map(|c| c.clone())
            .unwrap_or_default()
    }

    pub fn is_busy(&self) -> bool {
        self.busy.lock().map(|b| *b).unwrap_or(false)
    }

    pub fn send_command(&mut self, raw: &str) {
        let cmd = raw.trim();
        let cwd = self.cwd_display();

        if cmd.is_empty() {
            if let Ok(mut lines) = self.output_lines.lock() {
                push_line(&mut lines, TerminalLine::prompt_cmd(&cwd, ""));
            }
            self.scroll_to_bottom = true;
            return;
        }

        if cmd.eq_ignore_ascii_case("cls") || cmd.eq_ignore_ascii_case("clear") {
            self.clear();
            return;
        }

        if self.history.last().map(|s| s.as_str()) != Some(cmd) {
            self.history.push(cmd.to_string());
        }
        self.history_index = None;

        if let Ok(mut lines) = self.output_lines.lock() {
            push_line(&mut lines, TerminalLine::prompt_cmd(&cwd, cmd));
        }
        if let Ok(mut b) = self.busy.lock() {
            *b = true;
        }

        if let Some(stdin) = &mut self.stdin {
            let wrapped = format!(
                "{cmd}\r\nWrite-Output (\"{CWD_MARKER}\" + (Get-Location).Path)\r\n"
            );
            if let Err(e) = stdin
                .write_all(wrapped.as_bytes())
                .and_then(|_| stdin.flush())
            {
                if let Ok(mut lines) = self.output_lines.lock() {
                    push_line(
                        &mut lines,
                        TerminalLine::plain(
                            format!("Terminal write error: {e}"),
                            Color32::from_rgb(0xF8, 0x51, 0x49),
                        ),
                    );
                }
                if let Ok(mut b) = self.busy.lock() {
                    *b = false;
                }
                self.running = false;
            }
        }
        self.scroll_to_bottom = true;
    }

    pub fn clear(&mut self) {
        if let Ok(mut lines) = self.output_lines.lock() {
            lines.clear();
        }
        self.scroll_to_bottom = true;
    }

    pub fn interrupt(&mut self, ctx: egui::Context) {
        let cwd = PathBuf::from(self.cwd_display());
        let target = if cwd.is_dir() {
            cwd
        } else {
            self.initial_dir.clone()
        };
        self.start(&target, ctx);
        if let Ok(mut lines) = self.output_lines.lock() {
            push_line(
                &mut lines,
                TerminalLine::plain(
                    "^C (process stopped)".to_string(),
                    Color32::from_rgb(0xE2, 0xC0, 0x8D),
                ),
            );
        }
    }

    pub fn stop(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            #[cfg(windows)]
            {
                let pid = child.id();
                let mut kill_cmd = Command::new("taskkill");
                kill_cmd
                    .args(["/PID", &pid.to_string(), "/T", "/F"])
                    .creation_flags(CREATE_NO_WINDOW);
                let _ = kill_cmd.output();
            }
            let _ = child.kill();
            let _ = child.wait();
        }
        self.running = false;
        if let Ok(mut b) = self.busy.lock() {
            *b = false;
        }
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn read_stdout<R: std::io::Read>(
    reader: R,
    buf: Arc<Mutex<Vec<TerminalLine>>>,
    cur_dir: Arc<Mutex<String>>,
    busy: Arc<Mutex<bool>>,
    ctx: egui::Context,
) {
    let buffered = BufReader::new(reader);
    for raw_line in buffered.lines().map_while(Result::ok) {
        if let Some(path) = raw_line.strip_prefix(CWD_MARKER) {
            if let Ok(mut c) = cur_dir.lock() {
                *c = path.trim().to_string();
            }
            if let Ok(mut b) = busy.lock() {
                *b = false;
            }
            ctx.request_repaint();
            continue;
        }
        let parsed = parse_ansi_line(&raw_line, Color32::from_rgb(0xCC, 0xCC, 0xCC));
        if let Ok(mut lines) = buf.lock() {
            push_line(&mut lines, parsed);
        }
        ctx.request_repaint();
    }
}

fn read_stderr<R: std::io::Read>(
    reader: R,
    buf: Arc<Mutex<Vec<TerminalLine>>>,
    ctx: egui::Context,
) {
    let buffered = BufReader::new(reader);
    for raw_line in buffered.lines().map_while(Result::ok) {
        if raw_line.trim().is_empty() {
            continue;
        }
        let parsed = parse_ansi_line(&raw_line, Color32::from_rgb(0xF4, 0x87, 0x71));
        if let Ok(mut lines) = buf.lock() {
            push_line(&mut lines, parsed);
        }
        ctx.request_repaint();
    }
}

fn push_line(lines: &mut Vec<TerminalLine>, line: TerminalLine) {
    lines.push(line);
    if lines.len() > MAX_TERMINAL_LINES {
        let overflow = lines.len() - MAX_TERMINAL_LINES;
        lines.drain(0..overflow);
    }
}

fn parse_ansi_line(input: &str, default_color: Color32) -> TerminalLine {
    let mut spans = Vec::new();
    let mut current_color = default_color;
    let mut current_text = String::new();

    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            let mut params = String::new();
            let mut final_byte = '\0';
            for ch in chars.by_ref() {
                if ('@'..='~').contains(&ch) {
                    final_byte = ch;
                    break;
                }
                params.push(ch);
            }
            if final_byte == 'm' {
                if !current_text.is_empty() {
                    spans.push(AnsiSpan {
                        text: std::mem::take(&mut current_text),
                        color: current_color,
                    });
                }
                if params.is_empty() {
                    current_color = default_color;
                } else {
                    for code in params.split(';') {
                        match code.trim().parse::<u16>().unwrap_or(0) {
                            0 | 39 => current_color = default_color,
                            30 => current_color = Color32::from_rgb(0x66, 0x66, 0x66),
                            31 => current_color = Color32::from_rgb(0xCD, 0x31, 0x31),
                            32 => current_color = Color32::from_rgb(0x0D, 0xBC, 0x79),
                            33 => current_color = Color32::from_rgb(0xE5, 0xE5, 0x10),
                            34 => current_color = Color32::from_rgb(0x24, 0x72, 0xC8),
                            35 => current_color = Color32::from_rgb(0xBC, 0x3F, 0xBC),
                            36 => current_color = Color32::from_rgb(0x11, 0xA8, 0xCD),
                            37 => current_color = Color32::from_rgb(0xE5, 0xE5, 0xE5),
                            90 => current_color = Color32::from_rgb(0x76, 0x76, 0x76),
                            91 => current_color = Color32::from_rgb(0xF1, 0x4C, 0x4C),
                            92 => current_color = Color32::from_rgb(0x23, 0xD1, 0x8B),
                            93 => current_color = Color32::from_rgb(0xF5, 0xF5, 0x43),
                            94 => current_color = Color32::from_rgb(0x3B, 0x8E, 0xEA),
                            95 => current_color = Color32::from_rgb(0xD6, 0x70, 0xD6),
                            96 => current_color = Color32::from_rgb(0x29, 0xB8, 0xDB),
                            97 => current_color = Color32::from_rgb(0xFF, 0xFF, 0xFF),
                            _ => {}
                        }
                    }
                }
            }
            continue;
        }
        current_text.push(c);
    }

    if !current_text.is_empty() || spans.is_empty() {
        spans.push(AnsiSpan {
            text: current_text,
            color: current_color,
        });
    }

    TerminalLine { spans }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ansi_color_spans() {
        let line = parse_ansi_line("\x1b[32mOK\x1b[0m done", Color32::WHITE);
        assert_eq!(line.spans.len(), 2);
        assert_eq!(line.spans[0].text, "OK");
        assert_eq!(line.spans[0].color, Color32::from_rgb(0x0D, 0xBC, 0x79));
        assert_eq!(line.spans[1].text, " done");
        assert_eq!(line.spans[1].color, Color32::WHITE);
    }
}
