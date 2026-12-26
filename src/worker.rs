use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use crate::model::{CommitEntry, FileEntry, GitStatusSnapshot, SearchMatch};
use crate::services::fs::{self as fs_svc, SearchQuery};
use crate::services::git as git_svc;

pub enum WorkerTask {
    IndexWorkspace(PathBuf),
    RefreshGit(PathBuf),
    SearchWorkspace {
        root: PathBuf,
        query: SearchQuery,
    },
    GitPush(PathBuf),
    GitPull(PathBuf),
    GitFetch(PathBuf),
    GitSync(PathBuf),
    GitCommitAndPush {
        root: PathBuf,
        message: String,
    },
}

pub enum WorkerEvent {
    WorkspaceIndexed {
        root: PathBuf,
        files: Vec<FileEntry>,
    },
    GitRefreshed {
        status: GitStatusSnapshot,
        log: Vec<CommitEntry>,
    },
    SearchFinished {
        matches: Vec<SearchMatch>,
        truncated: bool,
        error: Option<String>,
    },
    GitOpFinished {
        message: String,
        is_error: bool,
        refresh_workspace: bool,
    },
}

/// Non-blocking background worker so Git network calls, indexing, and Search never freeze the UI.
pub struct BackgroundWorker {
    tx: Sender<WorkerTask>,
    rx: Receiver<WorkerEvent>,
    pub pending_jobs: usize,
}

impl BackgroundWorker {
    pub fn spawn(ctx: egui::Context) -> Self {
        let (task_tx, task_rx) = mpsc::channel::<WorkerTask>();
        let (event_tx, event_rx) = mpsc::channel::<WorkerEvent>();

        thread::spawn(move || {
            for task in task_rx {
                let event = execute_task(task);
                if event_tx.send(event).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });

        Self {
            tx: task_tx,
            rx: event_rx,
            pending_jobs: 0,
        }
    }

    pub fn send(&mut self, task: WorkerTask) {
        if self.tx.send(task).is_ok() {
            self.pending_jobs += 1;
        }
    }

    pub fn poll(&mut self) -> Vec<WorkerEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            self.pending_jobs = self.pending_jobs.saturating_sub(1);
            events.push(ev);
        }
        events
    }
}

fn execute_task(task: WorkerTask) -> WorkerEvent {
    match task {
        WorkerTask::IndexWorkspace(root) => {
            let files = fs_svc::collect_workspace_files(&root);
            WorkerEvent::WorkspaceIndexed { root, files }
        }
        WorkerTask::RefreshGit(root) => {
            let status = git_svc::get_status(&root);
            let log = if status.is_repo {
                git_svc::get_log(&root, 40)
            } else {
                Vec::new()
            };
            WorkerEvent::GitRefreshed { status, log }
        }
        WorkerTask::SearchWorkspace { root, query } => {
            let (matches, truncated, error) = fs_svc::search_workspace(&root, &query);
            WorkerEvent::SearchFinished {
                matches,
                truncated,
                error,
            }
        }
        WorkerTask::GitPush(root) => match git_svc::push(&root) {
            Ok(_) => WorkerEvent::GitOpFinished {
                message: "Pushed successfully.".to_string(),
                is_error: false,
                refresh_workspace: false,
            },
            Err(e) => WorkerEvent::GitOpFinished {
                message: format!("Push failed: {e}"),
                is_error: true,
                refresh_workspace: false,
            },
        },
        WorkerTask::GitPull(root) => match git_svc::pull(&root) {
            Ok(_) => WorkerEvent::GitOpFinished {
                message: "Pulled successfully.".to_string(),
                is_error: false,
                refresh_workspace: true,
            },
            Err(e) => WorkerEvent::GitOpFinished {
                message: format!("Pull failed: {e}"),
                is_error: true,
                refresh_workspace: false,
            },
        },
        WorkerTask::GitFetch(root) => match git_svc::fetch(&root) {
            Ok(_) => WorkerEvent::GitOpFinished {
                message: "Fetched from remote.".to_string(),
                is_error: false,
                refresh_workspace: false,
            },
            Err(e) => WorkerEvent::GitOpFinished {
                message: format!("Fetch failed: {e}"),
                is_error: true,
                refresh_workspace: false,
            },
        },
        WorkerTask::GitSync(root) => {
            if let Err(e) = git_svc::pull(&root) {
                return WorkerEvent::GitOpFinished {
                    message: format!("Pull failed: {e}"),
                    is_error: true,
                    refresh_workspace: false,
                };
            }
            match git_svc::push(&root) {
                Ok(_) => WorkerEvent::GitOpFinished {
                    message: "Synced (Pull + Push).".to_string(),
                    is_error: false,
                    refresh_workspace: true,
                },
                Err(e) => WorkerEvent::GitOpFinished {
                    message: format!("Push failed: {e}"),
                    is_error: true,
                    refresh_workspace: false,
                },
            }
        }
        WorkerTask::GitCommitAndPush { root, message } => match git_svc::commit(&root, &message) {
            Ok(_) => match git_svc::push(&root) {
                Ok(_) => WorkerEvent::GitOpFinished {
                    message: "Committed and pushed.".to_string(),
                    is_error: false,
                    refresh_workspace: false,
                },
                Err(e) => WorkerEvent::GitOpFinished {
                    message: format!("Committed, push failed: {e}"),
                    is_error: true,
                    refresh_workspace: false,
                },
            },
            Err(e) => WorkerEvent::GitOpFinished {
                message: format!("Commit failed: {e}"),
                is_error: true,
                refresh_workspace: false,
            },
        },
    }
}
