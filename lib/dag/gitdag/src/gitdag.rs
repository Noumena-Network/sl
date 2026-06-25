/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

use std::collections::HashSet;
use std::io;
use std::io::Read;
use std::ops::Deref;
use std::ops::DerefMut;
use std::path::Path;

use dag::Dag;
use dag::Vertex;
use dag::VertexListWithOptions;
use dag::ops::DagPersistent;
use fs_err as fs;
use gitstore::GitStore;
use gitstore::ObjectType;
use minibytes::Bytes;
use nonblocking::non_blocking_result;
use types::HgId;
use types::SerializationFormat;
use types::fetch_mode::FetchMode;

use crate::errors::MapDagError;
use crate::errors::into_local_anyhow;

/// `GitDag` maintains segmented changelog as an index on the Git commit graph.
/// It contains the commit hashes and their parent relationship. It does not
/// contain the commit messages or the git references.
///
/// This struct provides a "read-only" view for the commit graph. To read other
/// parts of the git repo, or make changes to the Git commit graph, use a
/// separate `git2::Repository` object.
///
/// The `dag` part is append-only. It might include vertexes no longer referred
/// by the git repo. Use `ancestors(git_heads())` to get commits referred by
/// the git repo, and use `&` to filter them.
const MAX_GIT_SHALLOW_FILE_BYTES: u64 = 1024 * 1024;

pub struct GitDag {
    dag: Dag,
}

impl GitDag {
    /// Creates `GitDag`. This does not automatically import Git references.
    /// The callsite is expected to read, resolve Git references, then call
    /// `sync_from_git` to import them.
    pub fn open(dag_dir: &Path) -> dag::Result<Self> {
        let dag = Dag::open(dag_dir)?;
        Ok(Self { dag })
    }

    /// Import heads (and ancestors) from Git objects to the `dag`.
    /// The commit hashes are imported, but not the commit messages.
    ///
    /// Settings like git's shadow history will be read from `git_dir`
    /// (like "repo/.git").
    pub fn import_from_git(
        &mut self,
        git_store: &GitStore,
        heads: VertexListWithOptions,
        git_dir: &Path,
    ) -> anyhow::Result<()> {
        if heads.is_empty() {
            return Ok(());
        }
        let shallow = read_git_shallow(git_dir)?;
        // git_repo is used to read local objects, not for reading references.
        sync_from_git(&mut self.dag, git_store, heads, shallow)?;
        Ok(())
    }
}

impl Deref for GitDag {
    type Target = Dag;

    fn deref(&self) -> &Self::Target {
        &self.dag
    }
}

impl DerefMut for GitDag {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.dag
    }
}

/// Read the .git/shallow files. It contains hex hashes that are the "stop"
fn read_bounded_utf8_file(path: &Path, max_bytes: u64) -> io::Result<String> {
    let file = fs::File::open(path)?;
    let mut contents = String::new();
    let bytes_read = file.take(max_bytes + 1).read_to_string(&mut contents)?;
    if bytes_read as u64 > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} exceeds {} bytes", path.display(), max_bytes),
        ));
    }
    Ok(contents)
}

fn read_git_shallow(git_dir: &Path) -> anyhow::Result<HashSet<HgId>> {
    // https://git-scm.com/docs/shallow
    // > $GIT_DIR/shallow lists commit object names and tells Git to pretend as if they are root
    // > commits (e.g. "git log" traversal stops after showing them; "git fsck" does not complain
    // > saying the commits listed on their "parent" lines do not exist).
    // > Each line contains exactly one object name. When read, a commit_graft will be constructed,
    // > which has nr_parent < 0 to make it easier to discern from user provided grafts.
    let path = git_dir.join("shallow");
    match read_bounded_utf8_file(&path, MAX_GIT_SHALLOW_FILE_BYTES) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.into()),
        Ok(text) => {
            let shallow = text
                .trim_ascii_end()
                .lines()
                .map(|line| HgId::from_hex(line.trim_ascii_end().as_ref()))
                .collect::<Result<HashSet<_>, _>>()
                .map_err(anyhow::Error::from);
            anyhow::Context::with_context(shallow, || format!("parsing {}", path.display()))
        }
    }
}

/// Read from Git commit objects. Build segments for provided heads.
fn sync_from_git(
    dag: &mut Dag,
    git_store: &GitStore,
    heads: VertexListWithOptions,
    shallow: HashSet<HgId>,
) -> anyhow::Result<()> {
    // Filter out non-commit (ex. tree) references.
    let mut filtered_heads = Vec::new();
    for (vertex, opts) in heads.vertex_options() {
        let id = HgId::from_slice(vertex.as_ref())?;
        // `has_obj` is not enough. We need to filter out objects of wrong type (ex. trees) too.
        // Sapling's references cannot be "tree"s.
        if into_local_anyhow(git_store.read_local_obj_optional(id, ObjectType::Commit))?.is_some() {
            filtered_heads.push((vertex, opts));
        }
    }
    let heads: VertexListWithOptions = filtered_heads.into();

    let git_store = git_store.clone();
    let parent_func = move |v: Vertex| -> dag::Result<Vec<Vertex>> {
        tracing::trace!("visiting git commit {:?}", &v);
        let id = HgId::from_slice(v.as_ref())
            .map_err(anyhow::Error::from)
            .context("converting to SHA1")?;
        if shallow.contains(&id) {
            // For shallow commits, their parents are forced to be empty.
            tracing::trace!(" git commit {:?} is shallow", &v);
            return Ok(Vec::new());
        }
        let bytes = git_store
            .read_obj(id, ObjectType::Commit, FetchMode::LocalOnly)
            .context("reading git commit")?;
        let bytes: Bytes = bytes.into();
        let text = bytes.into_text_lossy();
        let fields = format_util::commit_text_to_fields(text, SerializationFormat::Git);
        let parents: &[HgId] = fields
            .parents()
            .context("extracting parents from git commit")?
            .unwrap_or(&[]);
        Ok(parents
            .iter()
            .map(|id: &HgId| Vertex::copy_from(id.as_ref()))
            .collect())
    };
    let parents: Box<dyn Fn(Vertex) -> dag::Result<Vec<Vertex>> + Send + Sync> =
        Box::new(parent_func);

    non_blocking_result(dag.add_heads_and_flush(&parents, &heads))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::time::SystemTime;
    use std::time::UNIX_EPOCH;

    fn temp_git_dir(name: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("sapling-gitdag-{name}-{unique}"));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn read_git_shallow_missing_returns_empty() {
        let git_dir = temp_git_dir("missing");
        let shallow = read_git_shallow(&git_dir).unwrap();
        assert!(shallow.is_empty());
        fs::remove_dir_all(git_dir).unwrap();
    }

    #[test]
    fn read_git_shallow_rejects_oversized_file() {
        let git_dir = temp_git_dir("oversized");
        let path = git_dir.join("shallow");
        fs::write(&path, vec![b'a'; MAX_GIT_SHALLOW_FILE_BYTES as usize + 1]).unwrap();

        let err = read_git_shallow(&git_dir).unwrap_err();
        assert!(err.to_string().contains("exceeds"));

        fs::remove_dir_all(git_dir).unwrap();
    }
}
