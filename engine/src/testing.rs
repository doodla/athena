//! Helpers for the unit tests.

use crate::git::{Git, command};
use std::path::{Path, PathBuf};

/// An empty directory of this test's own, under cargo's target directory.
pub fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/unit-tests")
        .join(name);
    crate::home::remove_dir(&dir).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// `remote.git` in `dir` with one commit on the branch `target`, and a mirror of it. Returns that commit too.
pub fn mirror(dir: &Path) -> (Git, String) {
    let remote = Git::mirror(dir.join("remote.git")).unwrap();
    let tree = remote
        .run(&["hash-object", "-t", "tree", "-w", "/dev/null"])
        .unwrap();
    let start = remote.commit_tree(&tree, &[], "start").unwrap();
    remote
        .run(&["update-ref", "refs/heads/target", &start])
        .unwrap();
    let git = Git::mirror(dir.join("mirror.git")).unwrap();
    let url = dir.join("remote.git").display().to_string();
    assert_eq!(
        git.fetch(&url, "target", "refs/heads/target")
            .unwrap()
            .as_ref(),
        Some(&start)
    );
    (git, start)
}

/// A commit on top of `parent` with one file added or changed.
pub fn commit_file(git: &Git, parent: &str, path: &str, text: &str) -> String {
    let work = git.dir.with_extension("work");
    let index = git.dir.join("test-index");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join(path), text).unwrap();
    let here = |args: &[&str]| {
        let mut git_here = command();
        git_here
            .arg("--git-dir")
            .arg(&git.dir)
            .arg("--work-tree")
            .arg(&work)
            .env("GIT_INDEX_FILE", &index);
        let output = git_here.args(args).current_dir(&work).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    here(&["read-tree", parent]);
    here(&["add", "--", path]);
    git.commit_tree(&here(&["write-tree"]), &[parent], &format!("Change {path}"))
        .unwrap()
}

/// The real scanner when this machine has one: `SMALL_TEST_GITLEAKS`, or `gitleaks` in PATH.
pub fn gitleaks() -> Option<PathBuf> {
    let named = std::env::var_os("SMALL_TEST_GITLEAKS").map(PathBuf::from);
    let found = || {
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|dir| dir.join("gitleaks"))
            .find(|p| p.is_file())
    };
    named.or_else(found)
}
