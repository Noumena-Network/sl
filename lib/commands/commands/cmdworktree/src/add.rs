/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This software may be used and distributed according to the terms of the
 * GNU General Public License version 2.
 */

use std::collections::HashMap;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::Duration;

use clidispatch::ReqCtx;
use clidispatch::abort;
use cmdutil::ConfigExt;
use cmdutil::Result;
use fs_err as fs;
use repo::repo::Repo;
use uuid::Uuid;
use worktree::Group;
use worktree::WorktreeEntry;
use worktree::check_dest_not_in_repo;
use worktree::with_registry_lock;

use crate::WorktreeOpts;

fn sapling_executable() -> Result<PathBuf> {
    match std::env::var_os("HGEXECUTABLEPATH") {
        Some(path) if !path.is_empty() => Ok(PathBuf::from(path)),
        _ => Ok(std::env::current_exe()?),
    }
}

fn command_output_text(output: &std::process::Output) -> String {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    format!("{}{}", stdout, stderr)
}

fn parse_snapshot_id(output: &str) -> Option<String> {
    output
        .split(|ch: char| !ch.is_ascii_hexdigit())
        .find(|part| part.len() == 64 && part.chars().all(|ch| ch.is_ascii_hexdigit()))
        .map(str::to_owned)
}

fn run_sapling_command(exe: &Path, repo_path: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new(exe)
        .env("HGPLAIN", "1")
        .arg("-R")
        .arg(repo_path)
        .args(args)
        .output()?;
    let text = command_output_text(&output);
    if !output.status.success() {
        abort!("sl {} failed:\n{}", args.join(" "), text.trim_end());
    }
    Ok(text)
}

fn create_working_copy_snapshot(repo: &Repo) -> Result<String> {
    let output = run_sapling_command(
        &sapling_executable()?,
        repo.path(),
        &["--config", "ui.plain=1", "snapshot", "create"],
    )?;
    parse_snapshot_id(&output).ok_or_else(|| {
        std::io::Error::other(format!(
            "snapshot create did not produce a snapshot id:\n{}",
            output.trim_end()
        ))
        .into()
    })
}

fn restore_snapshot_in_worktree(dest: &Path, snapshot_id: &str) -> Result<()> {
    run_sapling_command(
        &sapling_executable()?,
        dest,
        &[
            "--config",
            "extensions.snapshot=",
            "snapshot",
            "update",
            "--clean",
            snapshot_id,
        ],
    )?;
    Ok(())
}

fn wait_for_usable_worktree(dest: &Path) -> bool {
    let Ok(exe) = sapling_executable() else {
        return false;
    };
    for _ in 0..90 {
        if dest.exists() && run_sapling_command(&exe, dest, &["status"]).is_ok() {
            return true;
        }
        thread::sleep(Duration::from_secs(1));
    }
    false
}

fn clone_failure_was_timeout(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        let message = cause.to_string();
        message.contains("Socket read failed: timed out") || message.contains("timed out")
    })
}

fn cleanup_partial_clone(repo: &Repo, dest: &Path) {
    let mut stable_absent_checks = 0;
    let mut restarted_isolated_eden = false;
    for attempt in 0..90 {
        let remove_result = edenfs_client::run_eden_remove(repo.config().as_ref(), dest);
        detach_linux_mount_surface(dest);
        cleanup_orphaned_client_dirs(repo, dest);
        if dest.exists() {
            if workspace_has_only_eden_placeholder(dest) || remove_result.is_ok() {
                let _ = fs::remove_dir_all(dest);
            }
        }
        if !dest.exists() && !eden_list_contains_checkout(repo, dest) {
            stable_absent_checks += 1;
            if stable_absent_checks >= 3 {
                return;
            }
        } else {
            stable_absent_checks = 0;
        }
        if attempt >= 10
            && !restarted_isolated_eden
            && !dest.exists()
            && source_uses_isolated_eden_base(repo)
            && eden_list_contains_checkout(repo, dest)
        {
            let _ = restart_eden_instance(repo);
            restarted_isolated_eden = true;
        }
        thread::sleep(Duration::from_secs(1));
    }
}

fn cleanup_orphaned_client_dirs(repo: &Repo, dest: &Path) {
    let Some(dest_name) = dest.file_name() else {
        return;
    };
    let Ok(source_client_dir) = edenfs_client::get_client_dir(repo.path()) else {
        return;
    };
    let Some(client_root) = source_client_dir.parent() else {
        return;
    };
    let Ok(entries) = fs::read_dir(client_root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let path = entry.path();
        if client_dir_name_can_belong_to_dest(&name, dest_name)
            && client_dir_config_allows_cleanup(&path, dest)
        {
            let _ = fs::remove_dir_all(path);
        }
    }
}

fn client_dir_name_can_belong_to_dest(name: &std::ffi::OsStr, dest_name: &std::ffi::OsStr) -> bool {
    if name == dest_name {
        return true;
    }
    let (Some(name), Some(dest_name)) = (name.to_str(), dest_name.to_str()) else {
        return false;
    };
    let Some(suffix) = name.strip_prefix(dest_name) else {
        return false;
    };
    suffix.len() > 1 && suffix.starts_with('-') && suffix[1..].chars().all(|ch| ch.is_ascii_digit())
}

fn client_dir_config_allows_cleanup(client_dir: &Path, dest: &Path) -> bool {
    let config_path = client_dir.join("config.toml");
    let Ok(config) = fs::read_to_string(&config_path) else {
        return true;
    };
    client_config_repository_path(&config).is_some_and(|path| path == dest)
}

fn client_config_repository_path(config: &str) -> Option<PathBuf> {
    let mut in_repository_section = false;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_repository_section = line == "[repository]";
            continue;
        }
        if !in_repository_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "path" {
            continue;
        }
        let value = value.trim();
        let unquoted = value.strip_prefix('"')?.split('"').next()?;
        return Some(PathBuf::from(unquoted));
    }
    None
}

fn eden_list_contains_checkout(repo: &Repo, dest: &Path) -> bool {
    let Ok(mut command) = edenfs_client::build_eden_command(repo.config().as_ref()) else {
        return false;
    };
    let Ok(output) = command.arg("list").output() else {
        return false;
    };
    let output = command_output_text(&output);
    let needle = dest.display().to_string();
    output
        .lines()
        .any(|line| line.split_whitespace().next() == Some(needle.as_str()))
}

fn source_uses_isolated_eden_base(repo: &Repo) -> bool {
    repo.config()
        .get_opt::<PathBuf>("edenfs", "basepath")
        .ok()
        .flatten()
        .is_some_and(|base| {
            base.components()
                .any(|component| component.as_os_str() == "workspaces")
        })
}

fn restart_eden_instance(repo: &Repo) -> Result<()> {
    let mut command = edenfs_client::build_eden_command(repo.config().as_ref())?;
    let output = command
        .args(["restart", "--full", "--force", "--only-if-running", "-y"])
        .output()?;
    if !output.status.success() {
        abort!(
            "failed to restart isolated EdenFS instance during worktree cleanup:\n{}",
            command_output_text(&output).trim_end()
        );
    }
    Ok(())
}

fn workspace_has_only_eden_placeholder(dest: &Path) -> bool {
    let Ok(mut entries) = fs::read_dir(dest) else {
        return false;
    };
    let Some(Ok(entry)) = entries.next() else {
        return true;
    };
    if entries.next().is_some() {
        return false;
    }
    entry.file_name() == "README_EDEN.txt"
}

#[cfg(target_os = "linux")]
fn detach_linux_mount_surface(dest: &Path) {
    let mounted = Command::new("findmnt")
        .arg("-T")
        .arg(dest)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false);
    if mounted {
        let _ = Command::new("umount").arg("-l").arg(dest).status();
    }
}

#[cfg(not(target_os = "linux"))]
fn detach_linux_mount_surface(_dest: &Path) {}

fn prepare_eden_clone_home(mount_timeout: &str) -> Result<PathBuf> {
    let home = std::env::temp_dir().join(format!("sl-worktree-eden-home-{:x}", Uuid::new_v4()));
    fs::create_dir_all(&home)?;
    fs::write(
        home.join(".edenrc"),
        format!("[clone]\nmount-timeout = \"{mount_timeout}\"\noff-mount-repo-dir = true\n"),
    )?;
    Ok(home)
}

pub(crate) fn run(ctx: &ReqCtx<WorktreeOpts>, repo: &Repo) -> Result<u8> {
    let logger = ctx.logger();
    let dest_str = match ctx.opts.args.get(1) {
        Some(value) => value,
        None => abort!("usage: sl worktree add PATH"),
    };
    let dest = util::path::strip_unc_prefix(util::path::canonical_path_allow_missing(dest_str)?);

    // Fast-fail before locking (re-checked inside lock).
    if dest.exists() {
        abort!("destination path '{}' already exists", dest.display());
    }

    check_dest_not_in_repo(&dest)?;

    let shared_store_path = repo.store_path().to_path_buf();

    let source_client_dir = edenfs_client::get_client_dir(repo.path())?;

    // Get the source repo's current commit so the new worktree starts at the same revision.
    let parents = workingcopy::fast_path_wdir_parents(repo.path(), repo.ident())?;
    let target = parents.p1().copied();

    // Replicate the source repo's scm type and active filters.
    // When edensparse is in requirements, the backing store should be filteredhg
    // (even with no filter paths configured). Otherwise the backing store is hg.
    // Read active filter paths from the source repo's .sl/sparse file.
    let clone_filters = repo
        .requirements
        .contains("edensparse")
        .then(|| -> anyhow::Result<_> {
            let paths = filters::util::read_filter_config(repo.dot_hg_path())?
                .map(|paths| paths.into_iter().map(|p| p.into_string().into()).collect())
                .unwrap_or_default();
            Ok(paths)
        })
        .transpose()?;

    // Pre-compute the canonical path for the source repo before acquiring the lock.
    let canonical_repo_path = fs::canonicalize(repo.path())
        .map(util::path::strip_unc_prefix)
        .unwrap_or_else(|_| repo.path().to_path_buf());

    let pre_hooks = hook::Hooks::from_config(repo.config(), ctx.io(), "pre-worktree-add");
    pre_hooks.run_hooks(
        Some(repo),
        true,
        Some(&HashMap::from([
            ("path".to_string(), dest.display().to_string()),
            (
                "source".to_string(),
                canonical_repo_path.display().to_string(),
            ),
        ])),
    )?;

    let snapshot_id = if ctx.opts.snapshot {
        Some(create_working_copy_snapshot(repo)?)
    } else {
        None
    };

    // Hold the registry lock across the clone and registry update so that
    // concurrent `worktree add` calls are serialized. The dest.exists()
    // check is repeated here while holding the lock to guard against races
    // in parallel `worktree add` calls, allowing us to cleanly exit rather
    // than letting clone fail.
    with_registry_lock(&shared_store_path, |registry| {
        if dest.exists() {
            abort!("destination path '{}' already exists", dest.display());
        }

        let existing_group_id = registry.find_group_for_path(&canonical_repo_path);
        let group_id = existing_group_id.unwrap_or_else(|| format!("{:x}", Uuid::new_v4()));

        // Create new EdenFS working copy.
        //
        // NOTE: If eden_clone fails after partially creating the checkout, EdenFS may have already
        // registered the mount. The registry won't be updated (we return early on error),
        // leaving an orphan checkout.
        //
        // If holding the registry lock for the duration of the clone is too
        // expensive, consider reserving the path in the registry (or a per-path
        // lock) before cloning, then finalizing the entry afterward.
        let clone_home = prepare_eden_clone_home("120")?;
        let clone_result = clone::eden_clone_with_eden_home(
            repo,
            &dest,
            target,
            clone_filters.clone(),
            &clone_home,
        );
        let _ = fs::remove_dir_all(&clone_home);
        match clone_result {
            Ok(()) => {}
            Err(err) if clone_failure_was_timeout(&err) => {
                if wait_for_usable_worktree(&dest) {
                    ctx.logger().warn(format!(
                        "worktree add hit an Eden clone timeout for {}, but the checkout became usable; continuing",
                        dest.display()
                    ));
                } else {
                    ctx.logger().warn(format!(
                    "worktree add hit an Eden clone timeout for {}; cleaning partial checkout and retrying once",
                    dest.display()
                ));
                    cleanup_partial_clone(repo, &dest);
                    let retry_home = prepare_eden_clone_home("0")?;
                    let retry_result = clone::eden_clone_with_eden_home(
                        repo,
                        &dest,
                        target,
                        clone_filters,
                        &retry_home,
                    );
                    let _ = fs::remove_dir_all(&retry_home);
                    if let Err(err) = retry_result {
                        if clone_failure_was_timeout(&err) && wait_for_usable_worktree(&dest) {
                            ctx.logger().warn(format!(
                            "worktree add retry hit an Eden clone timeout for {}, but the checkout became usable; continuing",
                            dest.display()
                        ));
                        } else {
                            ctx.logger().warn(format!(
                        "worktree add may have left a partial checkout; try running `eden rm {}` to recover",
                        dest.display()
                    ));
                            return Err(err);
                        }
                    }
                }
            }
            Err(err) => {
                ctx.logger().warn(format!(
                    "worktree add may have left a partial checkout; try running `eden rm {}` to recover",
                    dest.display()
                ));
                return Err(err);
            }
        }

        // Copy the sparse/filter config so the new worktree has the same active filters.
        clone::copy_sparse_config(repo.dot_hg_path(), &dest.join(repo.ident().dot_dir()))?;

        // Copy user-specific EdenFS config (redirections, prefetch profiles) from
        // the source worktree to the new one. Repo-level redirections from
        // .eden-redirections are applied automatically by the clone.
        clone::copy_eden_user_config(repo.config().as_ref(), &source_client_dir, &dest)?;

        if let Some(snapshot_id) = snapshot_id.as_deref() {
            if let Err(err) = restore_snapshot_in_worktree(&dest, snapshot_id) {
                ctx.logger().warn(format!(
                    "worktree add --snapshot may have left a partial checkout; try running `eden rm {}` to recover",
                    dest.display()
                ));
                return Err(err);
            }
        }

        let grp = registry
            .groups
            .entry(group_id.clone())
            .or_insert_with(|| Group::new(canonical_repo_path.clone()));

        grp.worktrees.insert(
            dest.clone(),
            WorktreeEntry {
                added: chrono::Utc::now().to_rfc3339(),
                label: if ctx.opts.label.is_empty() {
                    None
                } else {
                    Some(ctx.opts.label.clone())
                },
            },
        );

        Ok(())
    })?;

    logger.info(format!("created linked worktree at {}", dest.display()));

    let post_hooks = hook::Hooks::from_config(repo.config(), ctx.io(), "post-worktree-add");
    post_hooks.run_hooks(
        Some(repo),
        false,
        Some(&HashMap::from([
            ("path".to_string(), dest.display().to_string()),
            (
                "source".to_string(),
                canonical_repo_path.display().to_string(),
            ),
        ])),
    )?;

    Ok(0)
}
