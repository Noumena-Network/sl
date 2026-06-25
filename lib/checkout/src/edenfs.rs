/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::collections::HashMap;
#[cfg(feature = "eden")]
use std::fs::File;
#[cfg(feature = "eden")]
use std::io::Error;
#[cfg(feature = "eden")]
use std::io::ErrorKind;
#[cfg(feature = "eden")]
use std::io::Read;
use std::io::Write;
#[cfg(all(feature = "eden", unix))]
use std::os::unix::prelude::MetadataExt;
#[cfg(feature = "eden")]
use std::path::Path;
#[cfg(feature = "eden")]
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use anyhow::Context;
use anyhow::Result;
use anyhow::bail;
use configmodel::Config;
use configmodel::ConfigExt;
use context::CoreContext;
use manifest::Manifest;
use pathmatcher::AlwaysMatcher;
use progress_model::ProgressBar;
use progress_model::Registry;
use repo::repo::Repo;
#[cfg(feature = "eden")]
use spawn_ext::CommandExt;
use status::Status;
use status::StatusBuilder;
#[cfg(feature = "eden")]
use termlogger::TermLogger;
use treestate::filestate::StateFlags;
use types::HgId;
#[cfg(feature = "eden")]
use types::RepoPath;
use types::workingcopy_client::CheckoutConflict;
use types::workingcopy_client::CheckoutMode;
use types::workingcopy_client::ConflictType;
use workingcopy::client::WorkingCopyClient;
use workingcopy::util::walk_treestate;
use workingcopy::workingcopy::LockedWorkingCopy;
use workingcopy::workingcopy::WorkingCopy;

use crate::ActionMap;
use crate::Checkout;
use crate::CheckoutPlan;
use crate::actions::Action;
use crate::actions::UpdateAction;
use crate::actions::changed_metadata_to_action;
use crate::check_conflicts;
use crate::errors::EdenConflictError;

#[cfg(feature = "eden")]
const MAX_REDIRECTION_CONFIG_FILE_BYTES: u64 = 1024 * 1024;

#[cfg(feature = "eden")]
fn read_edenfs_config_text(path: &Path) -> Result<String, Error> {
    let file = File::open(path)?;
    let mut text = String::new();
    file.take(MAX_REDIRECTION_CONFIG_FILE_BYTES + 1)
        .read_to_string(&mut text)?;
    if text.len() as u64 > MAX_REDIRECTION_CONFIG_FILE_BYTES {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!(
                "edenfs config file '{}' exceeds maximum size of {} bytes",
                path.display(),
                MAX_REDIRECTION_CONFIG_FILE_BYTES,
            ),
        ));
    }
    Ok(text)
}

fn actionmap_from_eden_conflicts(
    config: &dyn Config,
    wc: &WorkingCopy,
    source_manifest: &impl Manifest,
    target_manifest: &impl Manifest,
    conflicts: Vec<CheckoutConflict>,
) -> Result<(ActionMap, Status)> {
    let mut modified = Vec::new();
    let mut removed = Vec::new();
    let mut added = Vec::new();
    let mut missing = Vec::new();
    let mut unknown = Vec::new();
    let treestate_binding = wc.treestate();
    let mut treestate = treestate_binding.lock();

    let (pb, _active) = if config.get_or_default("checkout", "progress.eden-enabled")? {
        let pb = progress_model::ProgressBarBuilder::new()
            .topic("Processing EdenFS conflicts")
            .unit("conflicts")
            .total(conflicts.len() as u64)
            .adhoc(true)
            .thread_local_parent()
            .pending();
        let active = ProgressBar::push_active(pb.clone(), Registry::main());
        (Some(pb), Some(active))
    } else {
        (None, None)
    };

    let mut map = HashMap::new();
    for conflict in conflicts {
        let action = match conflict.conflict_type {
            ConflictType::Error => {
                abort_on_eden_conflict_error(config, vec![conflict.clone()])?;
                None
            }
            ConflictType::UntrackedAdded | ConflictType::RemovedModified => {
                let conflict_path = conflict.path.as_repo_path();
                if conflict.conflict_type == ConflictType::UntrackedAdded {
                    let file_state = treestate
                        .normalized_get(conflict_path.as_str().as_bytes())?
                        .map_or(StateFlags::empty(), |f| f.state);
                    if file_state.intersects(StateFlags::EXIST_NEXT) {
                        // This means that the file was added, since it's
                        // visible in the treestate but EdenFS sees it as
                        // untracked
                        added.push(conflict_path.to_owned());
                    } else if !wc
                        .ignore_matcher
                        .match_relative(conflict_path.to_path().as_path(), false)
                    {
                        // If the treestate doesn't see the file, it means that
                        // the file is either ignored or untracked. There are
                        // some particular edge cases when we want to treat
                        // unknown files as special during checkout
                        unknown.push(conflict_path.to_owned());
                    }
                } else if let Some(file_state) =
                    treestate.normalized_get(conflict_path.as_str().as_bytes())?
                {
                    if file_state
                        .state
                        .intersects(StateFlags::EXIST_P1 | StateFlags::EXIST_P2)
                    {
                        // Seems like this code path never gets hit, but let's handle it anyways
                        removed.push(conflict_path.to_owned());
                    }
                }
                let meta = target_manifest.get_file(conflict_path)?.context(format!(
                    "file metadata for {} not found at destination commit",
                    conflict_path
                ))?;
                Some(Action::Update(UpdateAction::new(None, meta)))
            }
            ConflictType::ModifiedRemoved => {
                let conflict_path = conflict.path.as_repo_path();
                modified.push(conflict_path.to_owned());
                Some(Action::Remove)
            }
            ConflictType::ModifiedModified => {
                let conflict_path = conflict.path.as_repo_path();
                modified.push(conflict_path.to_owned());
                let old_meta = source_manifest.get_file(conflict_path)?.context(format!(
                    "file metadata for {} not found at source commit",
                    conflict_path
                ))?;
                let new_meta = target_manifest.get_file(conflict_path)?.context(format!(
                    "file metadata for {} not found at target commit",
                    conflict_path
                ))?;
                changed_metadata_to_action(old_meta, new_meta)
            }
            ConflictType::MissingRemoved => {
                let conflict_path = conflict.path.as_repo_path();
                missing.push(conflict_path.to_owned());
                Some(Action::Remove)
            }
            ConflictType::DirectoryNotEmpty => None,
        };
        if let Some(action) = action {
            map.insert(conflict.path, action);
        }
        if let Some(pb) = &pb {
            pb.increase_position(1);
        }
    }

    // This will generate something mostly equivalent to what one gets
    // with the status command
    let mut status_builder = StatusBuilder::new();
    status_builder = status_builder.modified(modified);
    status_builder = status_builder.removed(removed);
    status_builder = status_builder.added(added);
    status_builder = status_builder.unknown(unknown);
    status_builder = status_builder.deleted(missing);

    Ok((ActionMap { map }, status_builder.build()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdenFsMaterializationOutcome {
    Fresh,
    ConflictRendered,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdenFsMaterializationResult {
    pub outcome: EdenFsMaterializationOutcome,
    pub mount_generation: i64,
    pub mount_sequence_number: i64,
}

pub fn edenfs_materialize_target(
    ctx: &CoreContext,
    config: &dyn Config,
    client: Arc<dyn WorkingCopyClient>,
    target_commit: HgId,
    target_commit_tree_hash: HgId,
    parent_pb: Option<Arc<ProgressBar>>,
) -> anyhow::Result<EdenFsMaterializationOutcome> {
    let dry_run_conflicts = get_conflicts_with_progress(
        ctx,
        client.clone(),
        target_commit,
        target_commit_tree_hash,
        CheckoutMode::DryRun,
    )?;
    if let Some(parent_pb) = &parent_pb {
        parent_pb.increase_position(1);
    }
    abort_on_eden_conflict_error(config, dry_run_conflicts.clone())?;

    if dry_run_conflicts.is_empty() {
        let actual_conflicts = get_conflicts_with_progress(
            ctx,
            client,
            target_commit,
            target_commit_tree_hash,
            CheckoutMode::Normal,
        )?;
        if let Some(parent_pb) = &parent_pb {
            parent_pb.increase_position(1);
        }
        abort_on_eden_conflict_error(config, actual_conflicts)?;
        Ok(EdenFsMaterializationOutcome::Fresh)
    } else {
        let forced_conflicts = get_conflicts_with_progress(
            ctx,
            client,
            target_commit,
            target_commit_tree_hash,
            CheckoutMode::Force,
        )?;
        if let Some(parent_pb) = &parent_pb {
            parent_pb.increase_position(1);
        }
        abort_on_eden_conflict_error(config, forced_conflicts)?;
        Ok(EdenFsMaterializationOutcome::ConflictRendered)
    }
}

pub fn edenfs_checkout(
    ctx: &CoreContext,
    repo: &Repo,
    wc: &LockedWorkingCopy,
    target_commit: HgId,
    revert_conflicts: bool,
    flush_dirstate: bool,
) -> anyhow::Result<()> {
    // TODO (sggutier): try to unify these steps with the non-edenfs version of checkout
    let target_commit_tree_hash = repo.tree_resolver()?.get_root_id(&target_commit)?;

    let (pb, _active) = if ctx
        .config
        .get_or_default("checkout", "progress.eden-enabled")?
    {
        let topic = if cfg!(feature = "eden") {
            "EdenFS update"
        } else {
            "Git update"
        };
        let pb = progress_model::ProgressBarBuilder::new()
            .topic(topic.to_owned())
            .total(if revert_conflicts { 1 } else { 3 })
            .adhoc(false)
            .thread_local_parent()
            .pending();
        let active = ProgressBar::push_active(pb.clone(), Registry::main());
        (Some(pb), Some(active))
    } else {
        (None, None)
    };

    // Perform the actual checkout depending on the mode
    if revert_conflicts {
        edenfs_force_checkout(
            ctx,
            repo,
            wc,
            target_commit,
            target_commit_tree_hash,
            pb.clone(),
        )?
    } else {
        edenfs_noconflict_checkout(
            ctx,
            repo,
            wc,
            target_commit,
            target_commit_tree_hash,
            pb.clone(),
        )?
    }

    finalize_edenfs_checkout(
        ctx,
        repo,
        wc,
        target_commit,
        target_commit_tree_hash,
        flush_dirstate,
    )
}

fn finalize_edenfs_checkout(
    _ctx: &CoreContext,
    _repo: &Repo,
    wc: &LockedWorkingCopy,
    target_commit: HgId,
    target_commit_tree_hash: HgId,
    flush_dirstate: bool,
) -> anyhow::Result<()> {
    if fail::eval("checkout-pre-set-parents", |_| ()).is_some() {
        bail!("Error set by checkout-pre-set-parents FAILPOINTS");
    }

    wc.set_parents(vec![target_commit], Some(target_commit_tree_hash))?;
    if flush_dirstate {
        wc.treestate().lock().flush()?;
    }

    let updatestate_path = wc.dot_hg_path().join("updatestate");
    util::file::unlink_if_exists(updatestate_path)?;

    #[cfg(feature = "eden")]
    if _repo.requirements.contains("eden") {
        edenfs_redirect_fixup(&_ctx.logger, _repo.config(), wc)?;
    }

    Ok(())
}

#[cfg(feature = "eden")]
fn edenfs_checkout_journal_position(wc: &LockedWorkingCopy) -> anyhow::Result<(i64, i64)> {
    let client = wc.working_copy_client()?;
    let client = client
        .as_any()
        .downcast_ref::<edenfs_client::EdenFsClient>()
        .ok_or_else(|| {
            anyhow::anyhow!(
                "bug: edenfs materialization checkout used non-EdenFS working copy client"
            )
        })?;
    client.get_journal_position()
}

#[cfg(not(feature = "eden"))]
fn edenfs_checkout_journal_position(_wc: &LockedWorkingCopy) -> anyhow::Result<(i64, i64)> {
    bail!("edenfs materialization checkout requires the 'eden' feature");
}

pub fn edenfs_materialize_target_with_checkout(
    ctx: &CoreContext,
    repo: &Repo,
    wc: &LockedWorkingCopy,
    target_commit: HgId,
    parent_pb: Option<Arc<ProgressBar>>,
) -> anyhow::Result<EdenFsMaterializationResult> {
    let target_commit_tree_hash = repo.tree_resolver()?.get_root_id(&target_commit)?;
    let conflicts = get_conflicts_with_progress(
        ctx,
        wc.working_copy_client()?,
        target_commit,
        target_commit_tree_hash,
        CheckoutMode::DryRun,
    )?;
    if let Some(parent_pb) = &parent_pb {
        parent_pb.increase_position(1);
    }
    abort_on_eden_conflict_error(repo.config(), conflicts.clone())?;

    let outcome = if conflicts.is_empty() {
        edenfs_noconflict_checkout_from_conflicts(
            ctx,
            repo,
            wc,
            target_commit,
            target_commit_tree_hash,
            conflicts,
            parent_pb,
        )?;
        EdenFsMaterializationOutcome::Fresh
    } else {
        edenfs_force_checkout(
            ctx,
            repo,
            wc,
            target_commit,
            target_commit_tree_hash,
            parent_pb,
        )?;
        EdenFsMaterializationOutcome::ConflictRendered
    };

    finalize_edenfs_checkout(ctx, repo, wc, target_commit, target_commit_tree_hash, true)?;
    let (mount_generation, mount_sequence_number) = edenfs_checkout_journal_position(wc)?;
    Ok(EdenFsMaterializationResult {
        outcome,
        mount_generation,
        mount_sequence_number,
    })
}

fn create_edenfs_plan(
    wc: &WorkingCopy,
    config: &dyn Config,
    source_manifest: &impl Manifest,
    target_manifest: &impl Manifest,
    conflicts: Vec<CheckoutConflict>,
) -> Result<(CheckoutPlan, Status)> {
    let vfs = wc.vfs();
    let (actionmap, status) =
        actionmap_from_eden_conflicts(config, wc, source_manifest, target_manifest, conflicts)?;
    let checkout = Checkout::from_config(vfs.clone(), &config)?;
    Ok((checkout.plan_action_map(actionmap), status))
}

fn edenfs_noconflict_checkout_from_conflicts(
    ctx: &CoreContext,
    repo: &Repo,
    wc: &LockedWorkingCopy,
    target_commit: HgId,
    target_commit_tree_hash: HgId,
    conflicts: Vec<CheckoutConflict>,
    parent_pb: Option<Arc<ProgressBar>>,
) -> anyhow::Result<()> {
    let current_commit = wc.first_parent()?;
    let tree_resolver = repo.tree_resolver()?;
    let source_mf = tree_resolver.get(&current_commit)?;
    let target_mf = tree_resolver.get(&target_commit)?;

    let (plan, status) = create_edenfs_plan(wc, repo.config(), &source_mf, &target_mf, conflicts)?;
    if let Some(parent_pb) = &parent_pb {
        parent_pb.increase_position(1);
    }

    check_conflicts(repo, wc, &plan, &target_mf, &status)?;

    // Signal that an update is being performed
    let updatestate_path = wc.dot_hg_path().join("updatestate");
    util::file::atomic_write(&updatestate_path, |f| {
        write!(f, "{}", target_commit.to_hex())
    })?;

    // Do the actual checkout
    let actual_conflicts = get_conflicts_with_progress(
        ctx,
        wc.working_copy_client()?,
        target_commit,
        target_commit_tree_hash,
        CheckoutMode::Normal,
    )?;
    if let Some(parent_pb) = &parent_pb {
        parent_pb.increase_position(1);
    }
    abort_on_eden_conflict_error(repo.config(), actual_conflicts)?;

    // Execute the plan, applying changes to conflicting-ish files
    let apply_result = plan.apply_store(repo.file_store()?.as_ref())?;
    for (path, err) in apply_result.remove_failed {
        ctx.logger
            .warn(format!("update failed to remove {}: {:#}!\n", path, err));
    }

    Ok(())
}

fn edenfs_noconflict_checkout(
    ctx: &CoreContext,
    repo: &Repo,
    wc: &LockedWorkingCopy,
    target_commit: HgId,
    target_commit_tree_hash: HgId,
    parent_pb: Option<Arc<ProgressBar>>,
) -> anyhow::Result<()> {
    // Do a dry run to check if there will be any conflicts before modifying any actual files
    let conflicts = get_conflicts_with_progress(
        ctx,
        wc.working_copy_client()?,
        target_commit,
        target_commit_tree_hash,
        CheckoutMode::DryRun,
    )?;
    if let Some(parent_pb) = &parent_pb {
        parent_pb.increase_position(1);
    }

    edenfs_noconflict_checkout_from_conflicts(
        ctx,
        repo,
        wc,
        target_commit,
        target_commit_tree_hash,
        conflicts,
        parent_pb,
    )
}

fn edenfs_force_checkout(
    ctx: &CoreContext,
    repo: &Repo,
    wc: &LockedWorkingCopy,
    target_commit: HgId,
    target_commit_tree_hash: HgId,
    parent_pb: Option<Arc<ProgressBar>>,
) -> anyhow::Result<()> {
    // Try to run checkout on EdenFS on force mode, then check for network errors
    let conflicts = get_conflicts_with_progress(
        ctx,
        wc.working_copy_client()?,
        target_commit,
        target_commit_tree_hash,
        CheckoutMode::Force,
    )?;

    if let Some(parent_pb) = &parent_pb {
        parent_pb.increase_position(1);
    }

    abort_on_eden_conflict_error(repo.config(), conflicts)?;

    wc.clear_merge_state()?;

    // Tell EdenFS to forget about all changes in the working copy
    clear_edenfs_dirstate(wc)?;

    Ok(())
}

fn get_conflicts_with_progress(
    ctx: &CoreContext,
    client: Arc<dyn WorkingCopyClient>,
    node: HgId,
    tree_node: HgId,
    mode: CheckoutMode,
) -> Result<Vec<CheckoutConflict>> {
    thread::scope(|s| -> Result<_> {
        // Used to tell the progress bar thread to stop
        let checkout_revision_ref = Arc::new(());
        if ctx
            .config
            .get_or_default("checkout", "progress.eden-enabled")?
        {
            let scope_check = Arc::downgrade(&checkout_revision_ref);
            let interval_ms =
                ctx.config
                    .get_or("checkout", "progress.eden-update-interval-ms", || 50)?;
            let client = client.clone();
            let b = thread::Builder::new().name("eden-checkout-progress".to_owned());
            let pb = progress_model::ProgressBarBuilder::new()
                .topic(if mode == CheckoutMode::DryRun {
                    "Checking for conflicts"
                } else {
                    "Updating files"
                })
                .unit("files")
                .adhoc(true)
                .thread_local_parent()
                .pending();
            b.spawn_scoped(s, move || -> Result<_> {
                let mut max_total = 0;
                let _active = ProgressBar::push_active(pb.clone(), Registry::main());
                while scope_check.upgrade().is_some() {
                    if let Some(info) = client.checkout_progress()? {
                        pb.set_position(info.position);
                        // From the EdenFS side of things the total of inodes
                        // can decrease as EdenFS starts invalidating inodes
                        // (e.g., when updating from master) to null, so we have
                        // to keep a max. It can also increase if there are
                        // pending writes, so we cannot just keep the number
                        // from the beginning.
                        max_total = std::cmp::max(max_total, info.total);
                        pb.set_total(max_total);
                    }
                    thread::sleep(Duration::from_millis(interval_ms));
                }
                Ok(())
            })?;
        }
        client.checkout(&ctx.config, node, tree_node, mode)
    })
}

fn clear_edenfs_dirstate(wc: &LockedWorkingCopy) -> anyhow::Result<()> {
    let tbind = wc.treestate();
    let mut treestate = tbind.lock();
    let matcher = Arc::new(AlwaysMatcher::new());
    let mut tracked = Vec::new();
    walk_treestate(
        &mut treestate,
        matcher,
        StateFlags::empty(),
        StateFlags::TRACKED,
        StateFlags::empty(),
        |path, _state| {
            tracked.push(path);
            Ok(())
        },
    )?;
    for path in tracked {
        treestate.remove(path.as_byte_slice())?;
    }
    Ok(())
}

/// run `edenfsctl redirect fixup`, potentially in background.
///
/// If the `.eden-redirections` file does not exist in the working copy,
/// or is empty, run nothing.
///
/// Otherwise, parse the fixup directories, if they exist and look okay,
/// run `edenfsctl redirect fixup` in background. This reduces overhead
/// especially on Windows.
///
/// Otherwise, run in foreground. This is needed for automation that relies
/// on `checkout HASH` to setup critical repo redirections.
#[cfg(feature = "eden")]
pub fn edenfs_redirect_fixup(
    lgr: &TermLogger,
    config: &dyn Config,
    wc: &WorkingCopy,
) -> anyhow::Result<()> {
    use minibytes::Text;

    let is_okay = match is_edenfs_redirect_okay(wc).unwrap_or(Some(false)) {
        Some(r) => r,
        None => return Ok(()),
    };
    let arg0: Text = config
        .get_nonempty("edenfs", "command")
        .unwrap_or("edenfsctl".into());
    let args_raw: Text = config
        .get_nonempty("edenfs", "redirect-fixup")
        .unwrap_or("redirect fixup".into());
    let mut cmd0 = Command::new(arg0.as_ref());
    let cmd = cmd0
        .args(args_raw.split_whitespace())
        .current_dir(wc.vfs().root());
    if is_okay {
        cmd.spawn_detached()?;
    } else {
        lgr.io().disable_progress(true)?;
        let status = cmd.status();
        lgr.io().disable_progress(false)?;
        status
            .with_context(|| format!("running EdenFS redirect fixup command {arg0} {args_raw}"))?;
    }
    Ok(())
}

/// Whether the edenfs redirect directories look okay, or None if redirect is unnecessary.
#[cfg(feature = "eden")]
fn is_edenfs_redirect_okay(wc: &WorkingCopy) -> anyhow::Result<Option<bool>> {
    let vfs = wc.vfs();
    let mut redirections = HashMap::new();

    let client = wc.working_copy_client()?;
    let client = match client
        .as_any()
        .downcast_ref::<edenfs_client::EdenFsClient>()
    {
        Some(v) => v,
        None => anyhow::bail!("bug: edenfs_redirect called on non-eden working copy"),
    };

    // Check edenfs-client/src/redirect.rs for the config paths and file format.
    let client_paths = vec![
        wc.vfs().root().join(".eden-redirections"),
        client.client_path().join("config.toml"),
    ];

    for path in client_paths {
        // Cannot use vfs::read as config.toml is outside of the working copy
        let text = match read_edenfs_config_text(path.as_path()) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                tracing::debug!("is_edenfs_redirect_okay failed to check: {}", e);
                return Ok(Some(false));
            }
        };
        if let Ok(s) = toml::from_str::<toml::value::Table>(text.as_str()) {
            if let Some(r) = s.get("redirections").and_then(|v| v.as_table()) {
                for (k, v) in r.iter() {
                    redirections.insert(k.to_owned(), v.to_string());
                }
            }
        }
    }

    if redirections.is_empty() {
        return Ok(None);
    }

    #[cfg(unix)]
    let root_device_inode = vfs.metadata(RepoPath::empty())?.dev();
    for (path, kind) in redirections.into_iter() {
        let path_metadata = match vfs.metadata(RepoPath::from_str(path.as_str())?) {
            Ok(m) => m,
            Err(_) => continue,
        };
        if cfg!(windows) || kind == "symlink" {
            // kind is "bind" or "symlink". On Windows, "bind" is not supported
            if !path_metadata.is_symlink() {
                return Ok(Some(false));
            }
        } else {
            #[cfg(unix)]
            // Bind mount should have a different device inode
            if path_metadata.dev() == root_device_inode {
                return Ok(Some(false));
            }
        }
    }

    Ok(Some(true))
}

/// abort if there is a ConflictType.ERROR type of conflicts
#[cfg(feature = "eden")]
pub fn abort_on_eden_conflict_error(
    config: &dyn Config,
    conflicts: Vec<CheckoutConflict>,
) -> Result<(), EdenConflictError> {
    let propagate_error = config
        .get_or_default::<bool>("experimental", "abort-on-eden-conflict-error")
        .unwrap_or_default();

    for conflict in conflicts {
        if ConflictType::Error == conflict.conflict_type {
            if propagate_error {
                hg_metrics::increment_counter("abort_on_eden_conflict_error", 1);
                return Err(EdenConflictError {
                    path: conflict.path.into_string(),
                    message: conflict.message,
                });
            } else {
                hg_metrics::increment_counter("ignore_eden_conflict_error", 1);
            }
        }
    }
    Ok(())
}

// Dot-git doesn't currently return any conflicts so just leave empty for now.
#[cfg(not(feature = "eden"))]
pub fn abort_on_eden_conflict_error(
    config: &dyn Config,
    conflicts: Vec<CheckoutConflict>,
) -> Result<(), EdenConflictError> {
    let (_, _) = (config, conflicts);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::any::Any;
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use configset::ConfigSet;
    use context::CoreContext;
    use io::IO;
    use parking_lot::Mutex;
    use types::RepoPathBuf;
    use types::workingcopy_client::FileStatus;
    use types::workingcopy_client::ProgressInfo;
    use workingcopy::client::WorkingCopyClient;

    use super::*;

    #[derive(Default)]
    struct MockWorkingCopyClient {
        calls: Mutex<Vec<CheckoutMode>>,
        dry_run_conflicts: Mutex<Vec<CheckoutConflict>>,
        normal_conflicts: Mutex<Vec<CheckoutConflict>>,
        force_conflicts: Mutex<Vec<CheckoutConflict>>,
    }

    impl MockWorkingCopyClient {
        fn with_dry_run_conflicts(conflicts: Vec<CheckoutConflict>) -> Self {
            Self {
                dry_run_conflicts: Mutex::new(conflicts),
                ..Self::default()
            }
        }

        fn checkout_calls(&self) -> Vec<CheckoutMode> {
            self.calls.lock().clone()
        }
    }

    impl WorkingCopyClient for MockWorkingCopyClient {
        fn get_status(
            &self,
            _node: HgId,
            _list_ignored: bool,
        ) -> anyhow::Result<BTreeMap<RepoPathBuf, FileStatus>> {
            Ok(BTreeMap::new())
        }

        fn set_parents(&self, _p1: HgId, _p2: Option<HgId>, _p1_tree: HgId) -> anyhow::Result<()> {
            Ok(())
        }

        fn checkout_progress(&self) -> anyhow::Result<Option<ProgressInfo>> {
            Ok(None)
        }

        fn checkout(
            &self,
            _config: &dyn Config,
            _node: HgId,
            _tree_node: HgId,
            mode: CheckoutMode,
        ) -> anyhow::Result<Vec<CheckoutConflict>> {
            self.calls.lock().push(mode);
            Ok(match mode {
                CheckoutMode::DryRun => self.dry_run_conflicts.lock().clone(),
                CheckoutMode::Normal => self.normal_conflicts.lock().clone(),
                CheckoutMode::Force => self.force_conflicts.lock().clone(),
            })
        }

        fn as_any(&self) -> &dyn Any {
            self as &dyn Any
        }
    }

    fn test_ctx(abort_on_error: bool) -> CoreContext {
        let mut config = ConfigSet::new();
        if abort_on_error {
            config.set(
                "experimental",
                "abort-on-eden-conflict-error",
                Some("true"),
                &"test".into(),
            );
        }
        CoreContext::new(Arc::new(config), IO::null(), Vec::new()).with_null_logger()
    }

    fn conflict(conflict_type: ConflictType) -> CheckoutConflict {
        CheckoutConflict {
            path: RepoPathBuf::from_string("src/conflict.txt".to_string()).expect("repo path"),
            conflict_type,
            message: format!("{conflict_type:?}"),
        }
    }

    #[test]
    fn materialize_target_uses_normal_checkout_when_dry_run_is_clean() {
        let ctx = test_ctx(false);
        let client: Arc<dyn WorkingCopyClient> = Arc::new(MockWorkingCopyClient::default());
        let outcome = edenfs_materialize_target(
            &ctx,
            ctx.config.as_ref(),
            client.clone(),
            HgId::from_byte_array([0x11; HgId::len()]),
            HgId::from_byte_array([0x22; HgId::len()]),
            None,
        )
        .expect("materialize target");
        assert_eq!(outcome, EdenFsMaterializationOutcome::Fresh);
        let client = client
            .as_any()
            .downcast_ref::<MockWorkingCopyClient>()
            .expect("mock client");
        assert_eq!(
            client.checkout_calls(),
            vec![CheckoutMode::DryRun, CheckoutMode::Normal]
        );
    }

    #[test]
    fn materialize_target_uses_force_checkout_when_dry_run_detects_conflicts() {
        let ctx = test_ctx(false);
        let client: Arc<dyn WorkingCopyClient> =
            Arc::new(MockWorkingCopyClient::with_dry_run_conflicts(vec![
                conflict(ConflictType::ModifiedModified),
            ]));
        let outcome = edenfs_materialize_target(
            &ctx,
            ctx.config.as_ref(),
            client.clone(),
            HgId::from_byte_array([0x33; HgId::len()]),
            HgId::from_byte_array([0x44; HgId::len()]),
            None,
        )
        .expect("materialize target");
        assert_eq!(outcome, EdenFsMaterializationOutcome::ConflictRendered);
        let client = client
            .as_any()
            .downcast_ref::<MockWorkingCopyClient>()
            .expect("mock client");
        assert_eq!(
            client.checkout_calls(),
            vec![CheckoutMode::DryRun, CheckoutMode::Force]
        );
    }

    #[test]
    fn materialize_target_aborts_on_dry_run_error_conflicts_when_configured() {
        let ctx = test_ctx(true);
        let client: Arc<dyn WorkingCopyClient> =
            Arc::new(MockWorkingCopyClient::with_dry_run_conflicts(vec![
                conflict(ConflictType::Error),
            ]));
        let err = edenfs_materialize_target(
            &ctx,
            ctx.config.as_ref(),
            client.clone(),
            HgId::from_byte_array([0x55; HgId::len()]),
            HgId::from_byte_array([0x66; HgId::len()]),
            None,
        )
        .expect_err("error conflict should abort");
        assert!(
            err.to_string().contains("Error") || err.to_string().contains("error"),
            "unexpected error: {err:#}"
        );
        let client = client
            .as_any()
            .downcast_ref::<MockWorkingCopyClient>()
            .expect("mock client");
        assert_eq!(client.checkout_calls(), vec![CheckoutMode::DryRun]);
    }
}
