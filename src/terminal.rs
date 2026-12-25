use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_TERMINAL_LINES: usize = 1500;

pub struct TerminalSession {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    pub output_lines: Arc<Mutex<Vec<String>>>,
    pub input: String,
    pub history: Vec<String>,
    pub history_index: Option<usize>,
    pub running: bool,
    pub scroll_to_bottom: bool,
}

impl TerminalSession {
    pub fn new() -> Self {
        Self {
            child: None,
            stdin: None,
            output_lines: Arc::new(Mutex::new(Vec::new())),
            input: String::new(),
            history: Vec::new(),
            history_index: None,
            running: false,
            scroll_to_bottom: false,
        }
    }

    pub fn start(&mut self, cwd: &Path) {
        self.stop();

        let mut cmd = Command::new("powershell.exe");
        cmd.args(["-NoLogo", "-NoProfile", "-Command", "-"])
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
                let stdin = child.stdin.take();

                if let Ok(mut lines) = self.output_lines.lock() {
                    lines.clear();
                    lines.push(format!("PS {}> (lightcode terminal ready)", cwd.display()));
                }

                if let Some(out) = stdout {
                    let buf = Arc::clone(&self.output_lines);
                    thread::spawn(move || read_stream(out, buf, false));
                }
                if let Some(err) = stderr {
                    let buf = Arc::clone(&self.output_lines);
                    thread::spawn(move || read_stream(err, buf, true));
                }

                self.stdin = stdin;
                self.child = Some(child);
                self.running = true;
                self.scroll_to_bottom = true;
            }
            Err(e) => {
                if let Ok(mut lines) = self.output_lines.lock() {
                    lines.push(format!("[error] Failed to start PowerShell: {e}"));
                }
                self.running = false;
            }
        }
    }

    pub fn send_command(&mut self, raw: &str) {
        let cmd = raw.trim();
        if cmd.is_empty() {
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
            push_line(&mut lines, format!("PS> {cmd}"));
        }

        if let Some(stdin) = &mut self.stdin {
            let line = format!("{cmd}\r\n");
            if let Err(e) = stdin.write_all(line.as_bytes()).and_then(|_| stdin.flush()) {
                if let Ok(mut lines) = self.output_lines.lock() {
                    push_line(&mut lines, format!("[error] {e}"));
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

    pub fn stop(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.running = false;
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn read_stream<R: std::io::Read>(reader: R, buf: Arc<Mutex<Vec<String>>>, is_err: bool) {
    let buffered = BufReader::new(reader);
    for line in buffered.lines().map_while(Result::ok) {
        let cleaned = strip_ansi(&line);
        let formatted = if is_err && !cleaned.is_empty() {
            format!("[err] {cleaned}")
        } else {
            cleaned
        };
        if let Ok(mut lines) = buf.lock() {
            push_line(&mut lines, formatted);
        }
    }
}

fn push_line(lines: &mut Vec<String>, line: String) {
    lines.push(line);
    if lines.len() > MAX_TERMINAL_LINES {
        let overflow = lines.len() - MAX_TERMINAL_LINES;
        lines.drain(0..overflow);
    }
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for esc in chars.by_ref() {
                    if ('@'..='~').contains(&esc) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}
