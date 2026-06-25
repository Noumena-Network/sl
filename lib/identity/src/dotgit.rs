/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::path::PathBuf;

const MAX_DOTGIT_FILE_BYTES: usize = 8 * 1024;

fn read_dotgit_file(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut content = String::new();
    file.take((MAX_DOTGIT_FILE_BYTES + 1) as u64)
        .read_to_string(&mut content)
        .ok()?;
    if content.len() > MAX_DOTGIT_FILE_BYTES {
        return None;
    }
    Some(content)
}

/// Usually `.git` is a directory. However, submodule repo created by `git`
/// uses a file `.git` with the content `gitdir: ...`. This function attempts
/// to follow the file to get a directory. Best-effort.
pub fn follow_dotgit_path(mut git_dir: PathBuf) -> PathBuf {
    for _patience in 0..4 {
        let metadata = match fs::metadata(&git_dir) {
            Err(_) => break,
            Ok(v) => v,
        };
        if metadata.is_file() {
            let content = match read_dotgit_file(&git_dir) {
                None => break,
                Some(v) => v,
            };
            if let (Some(path), Some(root)) =
                (content.trim().strip_prefix("gitdir: "), git_dir.parent())
            {
                let new_git_dir = root.join(path);
                tracing::trace!(
                    "follow dotgit {} => {}",
                    git_dir.display(),
                    new_git_dir.display()
                );
                git_dir = new_git_dir;
                continue;
            }
        }
        break;
    }
    util::path::normalize(&git_dir)
}

/// `.git` mode specific logic to resolve `dot_dir`.
pub fn resolve_dot_dir_func(root: &Path, dot_dir: &'static str) -> PathBuf {
    assert!(dot_dir.starts_with(".git"));
    let dot_git_path = &follow_dotgit_path(root.join(".git"));
    dot_git_path.join("sl")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_dotgit_path_ignores_oversized_gitfile() {
        let root = tempfile::tempdir().expect("tempdir");
        let dotgit = root.path().join(".git");
        std::fs::write(&dotgit, vec![b'a'; MAX_DOTGIT_FILE_BYTES + 1]).expect("write");

        assert_eq!(
            follow_dotgit_path(dotgit.clone()),
            util::path::normalize(&dotgit)
        );
    }
}
