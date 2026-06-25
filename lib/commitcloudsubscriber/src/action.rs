/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::process::Child;
use std::process::Command;
use std::process::Output;
use std::process::Stdio;
use std::thread;
use std::time::Duration;
use std::time::Instant;

use anyhow::Result;
use log::error;
use log::info;
use serde_json::Value;

use crate::error::*;

pub struct CloudSyncTrigger;

const BACKUP_LOCK_FILENAME: &str = "infinitepushbackup.lock";
const SHARED_PATH_FILENAME: &str = "sharedpath";
const SYNC_PROGRESS_FILENAME: &str = "commitcloudsyncprogress";
const SYNC_ALREADY_IN_PROGRESS_PREFIX: &str = "background cloud sync is in progress:";
const SYNC_LOCK_HELD_FRAGMENT: &str = "infinitepushbackup.lock: timed out waiting for lock held";
const CLOUD_SYNC_CHILD_TIMEOUT: Duration = Duration::from_secs(300);

fn resolve_shared_hg_dir(repo_path: &Path) -> PathBuf {
    let hg_dir = repo_path.join(".hg");
    let shared_path_file = hg_dir.join(SHARED_PATH_FILENAME);

    if let Ok(shared_hg_dir) = fs::read_to_string(&shared_path_file) {
        let shared_hg_dir = shared_hg_dir.trim();
        if !shared_hg_dir.is_empty() {
            return PathBuf::from(shared_hg_dir);
        }
    }

    hg_dir
}

fn sync_in_progress_step(repo_path: &Path) -> Option<String> {
    let shared_hg_dir = resolve_shared_hg_dir(repo_path);

    if !shared_hg_dir.join(BACKUP_LOCK_FILENAME).exists() {
        return None;
    }

    let progress_file = shared_hg_dir.join(SYNC_PROGRESS_FILENAME);
    if let Ok(progress) = fs::read_to_string(progress_file) {
        if let Ok(progress_json) = serde_json::from_str::<Value>(&progress) {
            if let Some(step) = progress_json.get("step").and_then(Value::as_str) {
                if !step.trim().is_empty() {
                    return Some(step.to_owned());
                }
            }
        }
    }

    Some("synchronizing".to_owned())
}

fn sync_already_in_progress_message(output: &Output) -> Option<String> {
    let stdout = String::from_utf8_lossy(&output.stdout);
    if let Some(line) = stdout
        .lines()
        .find(|line| line.contains(SYNC_ALREADY_IN_PROGRESS_PREFIX))
    {
        return Some(line.trim().to_owned());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains(SYNC_LOCK_HELD_FRAGMENT) {
        return Some("background cloud sync is in progress".to_owned());
    }

    None
}

struct TimedChildOutput {
    output: Output,
    timed_out: bool,
}

fn wait_child_with_timeout(mut child: Child, timeout: Duration) -> Result<TimedChildOutput> {
    let started = Instant::now();
    loop {
        if child.try_wait()?.is_some() {
            return Ok(TimedChildOutput {
                output: child.wait_with_output()?,
                timed_out: false,
            });
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            return Ok(TimedChildOutput {
                output: child.wait_with_output()?,
                timed_out: true,
            });
        }
        thread::sleep(Duration::from_millis(250));
    }
}

impl CloudSyncTrigger {
    pub fn fire<P: AsRef<Path>>(
        sid: &String,
        path: P,
        retries: u32,
        version: Option<u64>,
        workspace: String,
        reason: String,
    ) -> Result<()> {
        let path = path.as_ref();
        let mut workspace_args = vec!["--raw-workspace-name".to_owned(), workspace];
        if let Some(version) = version {
            workspace_args.append(&mut vec![
                "--workspace-version".to_owned(),
                version.to_string(),
            ]);
        }
        for i in 0..retries {
            if let Some(step) = sync_in_progress_step(path) {
                info!("{} Skip `sl cloud sync`: {}", sid, step);
                return Ok(());
            }

            let now = Instant::now();
            let child = Command::new("sl")
                .current_dir(path)
                .env(identity::default().env_name("PLAIN").as_ref(), "hint")
                .env("EDENSCM_LOG", "clienttelemetry=info")
                .env("SAPLING_CLIENT_ENTRY_POINT", "scm_daemon")
                .args(vec!["cloud", "sync"])
                .arg("--check-autosync-enabled")
                .arg("--use-bgssh")
                .arg("--best-effort")
                .args(&workspace_args)
                .args(vec!["--reason", &reason])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?; // do not retry if failed to start

            info!(
                "{} Fire `sl cloud sync` attempt {}, spawned process id '{}'",
                sid,
                i,
                child.id()
            );

            let timed_output = wait_child_with_timeout(child, CLOUD_SYNC_CHILD_TIMEOUT)?;
            let output = timed_output.output;

            info!(
                "{} stdout: \n{}",
                sid,
                String::from_utf8_lossy(&output.stdout).trim()
            );
            info!(
                "{} stderr: \n{}",
                sid,
                String::from_utf8_lossy(&output.stderr).trim()
            );
            let end = now.elapsed();
            info!(
                "{} Cloud Sync time: {} sec {} ms",
                sid,
                end.as_secs(),
                end.subsec_nanos() as u64 / 1_000_000
            );
            if timed_output.timed_out {
                error!(
                    "{} `sl cloud sync` exceeded {} sec timeout and was killed",
                    sid,
                    CLOUD_SYNC_CHILD_TIMEOUT.as_secs()
                );
                return Err(ErrorKind::CommitCloudHgCloudSyncError(format!(
                    "process exceeded {} sec timeout, retry later",
                    CLOUD_SYNC_CHILD_TIMEOUT.as_secs()
                ))
                .into());
            }
            if !output.status.success() {
                if let Some(message) = sync_already_in_progress_message(&output) {
                    info!("{} Skip `sl cloud sync`: {}", sid, message);
                    return Ok(());
                }
                error!("{} Process exited with: {}", sid, output.status);
                if i == retries - 1 {
                    return Err(ErrorKind::CommitCloudHgCloudSyncError(format!(
                        "process exited with: {}, retry later",
                        output.status
                    ))
                    .into());
                }
            } else {
                info!("{} Cloud Sync was successful", sid);
                return Ok(());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    use tempfile::tempdir;

    use super::sync_already_in_progress_message;
    use super::sync_in_progress_step;

    #[test]
    fn reads_sync_progress_from_shared_hg_dir() {
        let dir = tempdir().unwrap();
        let workspace = dir.path().join("workspace");
        let workspace_hg = workspace.join(".hg");
        let shared_hg = dir.path().join("shared").join(".hg");

        std::fs::create_dir_all(&workspace_hg).unwrap();
        std::fs::create_dir_all(&shared_hg).unwrap();
        std::fs::write(
            workspace_hg.join("sharedpath"),
            format!("{}\n", shared_hg.display()),
        )
        .unwrap();
        std::fs::write(shared_hg.join("infinitepushbackup.lock"), b"locked").unwrap();
        std::fs::write(
            shared_hg.join("commitcloudsyncprogress"),
            r#"{"step":"starting synchronizing with 'user/test'","data":{}}"#,
        )
        .unwrap();

        assert_eq!(
            sync_in_progress_step(&workspace),
            Some("starting synchronizing with 'user/test'".to_owned())
        );
    }

    #[test]
    fn falls_back_to_generic_sync_message_without_progress_file() {
        let dir = tempdir().unwrap();
        let workspace = dir.path().join("workspace");
        let workspace_hg = workspace.join(".hg");
        let shared_hg = dir.path().join("shared").join(".hg");

        std::fs::create_dir_all(&workspace_hg).unwrap();
        std::fs::create_dir_all(&shared_hg).unwrap();
        std::fs::write(
            workspace_hg.join("sharedpath"),
            format!("{}\n", shared_hg.display()),
        )
        .unwrap();
        std::fs::write(shared_hg.join("infinitepushbackup.lock"), b"locked").unwrap();

        assert_eq!(
            sync_in_progress_step(&workspace),
            Some("synchronizing".to_owned())
        );
    }

    #[test]
    fn parses_sync_in_progress_output() {
        let output = Output {
            status: ExitStatus::from_raw(256),
            stdout:
                b"background cloud sync is in progress: starting synchronizing with 'user/test'\n"
                    .to_vec(),
            stderr: vec![],
        };

        assert_eq!(
            sync_already_in_progress_message(&output),
            Some(
                "background cloud sync is in progress: starting synchronizing with 'user/test'"
                    .to_owned()
            )
        );
    }
}
