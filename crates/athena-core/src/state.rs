//! The state directory of one repository (design §2.4).
//!
//! It holds what lives on one machine while work runs: snapshots, live copies of records not yet
//! committed, partial usage of running invocations, the process-group registry, locks, the kill switch,
//! and per-job build directories. Once a job's records are committed, nothing here matters.

use anyhow::{Context, Result};
use athena_agent::procs::Registry;
use athena_data::JobId;
use athena_data::records::{Candidate, CheckRun};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};

/// A stage of a run, as the run pipeline enters it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Producer,
    Checks,
    Verifier,
    Landing,
}

impl Stage {
    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Producer => "producer",
            Stage::Checks => "checks",
            Stage::Verifier => "verifier",
            Stage::Landing => "landing",
        }
    }
}

/// Told by the run pipeline each time it enters a stage of a job: every producer invocation (so the
/// producer's send-back after a failed self-check reports `Producer` again), the checks, the verifier and
/// the landing. Nothing infers a stage from output text; this is the one source.
pub trait StageSink {
    fn enter(&self, job: &JobId, stage: Stage);
}

/// The sink that ignores every report, for callers that do not track stages.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoStages;

impl StageSink for NoStages {
    fn enter(&self, _job: &JobId, _stage: Stage) {}
}

/// One repository's state directory.
#[derive(Debug, Clone)]
pub struct StateDir {
    root: PathBuf,
    remover: Remover,
    free_space: FreeSpace,
}

/// The file of the working-copy marker, in the state root (see [`StateDir::hold_working_copy`]).
const WORKING_COPY_MARKER: &str = "working-copy.lock";

/// A held lock; released on drop.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

impl StateDir {
    pub fn new(root: PathBuf) -> StateDir {
        StateDir {
            root,
            remover: crate::pin::remove_tree,
            free_space: crate::disk::df_free_bytes,
        }
    }

    /// The state directory for the repository whose common git directory is `common_dir`.
    pub fn for_repository(common_dir: &Path) -> StateDir {
        StateDir::new(athena_data::paths::repo_state_dir(common_dir))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn registry(&self) -> Registry {
        Registry::new(&self.root)
    }

    /// Where introspection events wait while the kill switch is on: one JSON file per event. `athena start`
    /// runs them. It lies outside the repository, so it is not a record.
    pub fn introspect_pending_dir(&self) -> PathBuf {
        self.root.join("introspect-pending")
    }

    /// The job's own directory: snapshots, live records, build directories.
    pub fn job_dir(&self, job: &JobId) -> PathBuf {
        self.root.join("jobs").join(job.as_str())
    }

    /// The producer's live work tree: where its snapshot is created and where its invocations run. The
    /// producer stage and anything that names the work tree of a running job use this one path. It is not
    /// [`kept_work_dir`](StateDir::kept_work_dir), which holds the work of a job that timed out.
    pub fn work_dir(&self, job: &JobId) -> PathBuf {
        self.job_dir(job).join("work")
    }

    /// Where the work tree of a job whose producer hit its deadline is kept when no candidate commit could be
    /// built from it, and where older timed out jobs kept it. A deadline normally keeps its edits as a
    /// candidate commit instead, and this directory is then never made. It lies outside the job's own
    /// directory, which closing removes, so a retry can start from it.
    pub fn kept_work_dir(&self, job: &JobId) -> PathBuf {
        self.root.join("kept").join(job.as_str()).join("work")
    }

    /// Removes the kept work tree of `job`, if any, and its now empty parent. A job that kept a candidate
    /// commit has none, and the call does nothing.
    pub fn remove_kept_work(&self, job: &JobId) {
        let dir = self.root.join("kept").join(job.as_str());
        let _ = (self.remover)(&dir);
    }

    /// Where records of a job are mirrored until they are committed.
    pub fn live_dir(&self, job: &JobId) -> PathBuf {
        self.job_dir(job).join("live")
    }

    fn lock_file(&self, path: PathBuf) -> Result<File> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))
    }

    /// The repository lock, held while Athena writes to the user's repository.
    pub fn lock_repository(&self) -> Result<Lock> {
        let file = self.lock_file(self.root.join("repository.lock"))?;
        file.lock()?;
        Ok(Lock { _file: file })
    }

    /// The job lock, held by the one command that is running a job. Fails at once if another holds it.
    pub fn try_lock_job(&self, job: &JobId) -> Result<Option<Lock>> {
        let file = self.lock_file(self.job_dir(job).join("job.lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Lock { _file: file })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }

    /// Whether another handle holds the job lock of `job` right now. It is a probe, not a lock: it opens an
    /// existing `job.lock` (never creating one, so a job with no lock file reads as not held and nothing is
    /// created in its directory), takes a shared lock and lets it go at once. A shared lock conflicts only
    /// with the exclusive lock [`try_lock_job`](StateDir::try_lock_job) takes. For the microseconds the probe
    /// holds it, a command that tries to lock that same job can be refused as already running.
    pub fn job_lock_held(&self, job: &JobId) -> bool {
        let Ok(file) = File::options()
            .read(true)
            .open(self.job_dir(job).join("job.lock"))
        else {
            return false;
        };
        matches!(
            file.try_lock_shared(),
            Err(std::fs::TryLockError::WouldBlock)
        )
    }

    /// The marker a landing, or the rebuild of the branch after a pull request merged, holds for as long as it
    /// uses the user's checked-out working copy. It is a lock on `working-copy.lock` that also carries `what`
    /// (and the process id) as text, so a hand-run command can name the landing it was refused for. A section
    /// takes it before [`lock_repository`](StateDir::lock_repository), and no code that holds the repository
    /// lock takes it, so the two cannot wait on each other. It waits while another section holds it. The
    /// file is left in place on release; the text of a released marker is never read.
    pub fn hold_working_copy(&self, what: &str) -> Result<Lock> {
        use std::io::Write;
        let file = self.lock_file(self.root.join(WORKING_COPY_MARKER))?;
        file.lock()?;
        file.set_len(0)?;
        let text = format!("{what} (pid {})", std::process::id());
        (&file).write_all(text.as_bytes())?;
        Ok(Lock { _file: file })
    }

    /// The text of the landing that holds the working copy right now, or `None` when none does. It is a
    /// probe, not a lock: it opens an existing marker file (never creating one), takes a shared lock and
    /// lets it go at once, so it never waits. The text is read only while the lock is held by another
    /// handle, so the text a released or dead holder left behind reads as not held. A holder whose text is
    /// not yet written or cannot be read is named `a landing`.
    pub fn working_copy_holder(&self) -> Option<String> {
        use std::io::Read;
        let mut file = File::options()
            .read(true)
            .open(self.root.join(WORKING_COPY_MARKER))
            .ok()?;
        if !matches!(
            file.try_lock_shared(),
            Err(std::fs::TryLockError::WouldBlock)
        ) {
            return None;
        }
        let mut text = String::new();
        let _ = file.read_to_string(&mut text);
        let text = text.trim();
        Some(if text.is_empty() {
            "a landing".to_string()
        } else {
            text.to_string()
        })
    }

    /// Refuses `command`, a hand-run command that would write to the working copy, while a landing holds it.
    /// The error names the landing and says nothing was written; with no landing it is `Ok` and does nothing.
    pub fn refuse_if_working_copy_held(&self, command: &str) -> Result<()> {
        match self.working_copy_holder() {
            None => Ok(()),
            Some(holder) => anyhow::bail!(
                "`athena {command}` was refused: {holder} is using the working copy, and nothing was written. \
                 Run it again when the landing has ended"
            ),
        }
    }

    /// The jobs other than `except` that are in flight: a process holds the job lock and the job has a
    /// producer work tree or a producer build directory. A leftover directory of a process that died holds no
    /// lock and does not count; acting on such leftovers is recovery, not this check.
    pub fn other_jobs_in_flight(&self, except: &JobId) -> Vec<JobId> {
        self.job_ids()
            .into_iter()
            .filter(|id| id != except)
            .filter(|id| self.work_dir(id).exists() || self.produce_dir(id).exists())
            .filter(|id| self.job_lock_held(id))
            .collect()
    }

    /// The producer's per-job worktree and build directory, for the life of the returned guard. See
    /// [`JobWorktree`].
    pub fn job_worktree(&self, job: &JobId) -> JobWorktree {
        let worktree = JobWorktree {
            state: self.clone(),
            job: job.clone(),
        };
        // A run that was killed may have left both behind: the producer starts from nothing.
        worktree.remove();
        worktree
    }

    /// Writes a record's live copy, so `athena close` can commit it if this process dies first.
    pub fn write_live(&self, job: &JobId, path: &str, bytes: &[u8]) -> Result<()> {
        let full = self.live_dir(job).join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(full, bytes)?;
        Ok(())
    }

    /// Every live record of a job: (repository path, bytes).
    pub fn live_records(&self, job: &JobId) -> Result<Vec<(String, Vec<u8>)>> {
        let base = self.live_dir(job);
        let mut out = Vec::new();
        if base.exists() {
            collect(&base, &base, &mut out)?;
        }
        out.sort();
        Ok(out)
    }

    /// The file where an invocation's running usage is persisted.
    pub fn partial_usage_file(&self, job: &JobId, seq: u32) -> PathBuf {
        self.job_dir(job)
            .join("usage")
            .join(format!("{seq:02}.json"))
    }

    /// Replaces how a job directory is removed. Tests use it to make removal fail after the job's closing
    /// commit; the default restores write access to read-only mounts and removes the tree.
    pub fn with_remover(mut self, remover: Remover) -> StateDir {
        self.remover = remover;
        self
    }

    /// Replaces how free disk space is read. Tests use it to simulate a full or a recovered disk; the default
    /// asks `df`.
    pub fn with_free_space(mut self, free_space: FreeSpace) -> StateDir {
        self.free_space = free_space;
        self
    }

    /// Free bytes on the disk that holds the state directory, or `None` when they cannot be read. An unknown
    /// amount never holds or fails a job.
    pub fn free_bytes(&self) -> Option<u64> {
        (self.free_space)(&self.root).ok()
    }

    /// The directories of the jobs that have one here, in name order.
    pub fn job_ids(&self) -> Vec<JobId> {
        let Ok(entries) = std::fs::read_dir(self.root.join("jobs")) else {
            return Vec::new();
        };
        let mut ids: Vec<JobId> = entries
            .flatten()
            .filter(|e| e.path().is_dir())
            .filter_map(|e| JobId::parse(&e.file_name().to_string_lossy()).ok())
            .collect();
        ids.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        ids
    }

    /// Removes only the build directory (`target/`) of `job`, keeping its source, snapshots and records.
    /// Returns the allocated bytes it held, or the system's message when removal failed.
    pub fn remove_target(&self, job: &JobId) -> std::result::Result<u64, String> {
        let dir = self.job_dir(job).join("target");
        if !dir.exists() {
            return Ok(0);
        }
        let bytes = allocated_bytes(&dir);
        (self.remover)(&dir)
            .map(|()| bytes)
            .map_err(|e| e.to_string())
    }

    /// The producer's build directory of `job` (`CARGO_TARGET_DIR` is `<job dir>/target/produce`).
    pub fn produce_dir(&self, job: &JobId) -> PathBuf {
        self.job_dir(job).join("target").join("produce")
    }

    /// Removes only the producer's build directory of `job`, keeping the rest of `target/` (the checks'
    /// own build directory). Returns the allocated bytes it held, or the system's message when removal failed.
    pub fn remove_produce(&self, job: &JobId) -> std::result::Result<u64, String> {
        let dir = self.produce_dir(job);
        if !dir.exists() {
            return Ok(0);
        }
        let bytes = allocated_bytes(&dir);
        (self.remover)(&dir)
            .map(|()| bytes)
            .map_err(|e| e.to_string())
    }

    /// Where the resume mark of `job` is kept. It lies outside the job's own directory, which closing
    /// removes, so `athena retry` can resume from the built candidate after the job stopped.
    pub fn resume_file(&self, job: &JobId) -> PathBuf {
        self.root
            .join("kept")
            .join(job.as_str())
            .join("resume.json")
    }

    /// Writes the resume mark of `job`, replacing an earlier one.
    pub fn write_resume(&self, job: &JobId, mark: &ResumeMark) -> Result<()> {
        let path = self.resume_file(job);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, serde_json::to_vec(mark)?)
            .with_context(|| format!("writing {}", path.display()))
    }

    /// The resume mark of `job`; `None` when there is none or it cannot be read.
    pub fn read_resume(&self, job: &JobId) -> Option<ResumeMark> {
        let bytes = std::fs::read(self.resume_file(job)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// Removes the resume mark of `job`, and its directory when nothing else is kept there.
    pub fn remove_resume(&self, job: &JobId) {
        let file = self.resume_file(job);
        let _ = std::fs::remove_file(&file);
        // `remove_dir` removes only an empty directory: other kept work stays.
        if let Some(dir) = file.parent() {
            let _ = std::fs::remove_dir(dir);
            if let Some(kept) = dir.parent() {
                let _ = std::fs::remove_dir(kept);
            }
        }
    }

    /// The local marker that says `job` was held for lack of disk space: at dispatch (the job stays queued),
    /// or later, before its checks or its verifier (the job stays dispatched with no process, and the next
    /// drain resumes it from its kept candidate). It records the free and required amounts.
    pub fn hold_file(&self, job: &JobId) -> PathBuf {
        self.root
            .join("holds")
            .join(format!("{}.json", job.as_str()))
    }

    /// Where the build-slot lock files and the waiting queue live ([`crate::slots`]). One directory per
    /// repository, shared by every Athena command that runs on it.
    pub fn slots_dir(&self) -> PathBuf {
        self.root.join("slots")
    }

    /// Where the build-folder slot lives: the one exclusive hold on a job's build folder, taken for the build
    /// life of a job (`crate::disk::BuildFolder`). It is a directory of its own, so its count is not the
    /// check slots' `max_check_slots`. Asking creates nothing.
    pub fn build_folder_dir(&self) -> PathBuf {
        self.root.join("build-folder")
    }

    /// The file that names the job holding the build-folder slot, written while it holds it. The queue reads
    /// only its own lock and ticket files, so this file in the same directory does not disturb it.
    pub fn build_folder_holder_file(&self) -> PathBuf {
        self.build_folder_dir().join("holder")
    }

    /// The directory that holds the build slots' warm target directories. Unlike a job's directory it is never
    /// removed when a job ends: it belongs to the slots, not to any job
    /// (`docs/design/agent-and-build-slots.md` section 5.3).
    pub fn build_slots_dir(&self) -> PathBuf {
        self.root.join("build-slots")
    }

    /// The warm target directory of build slot `n`: `<state>/build-slots/<n>/target`. A job's `CARGO_TARGET_DIR`
    /// is linked to it for the duration of one command.
    pub fn slot_target(&self, n: usize) -> PathBuf {
        self.build_slots_dir().join(n.to_string()).join("target")
    }

    /// Makes the target directories of slots `0..count` when they do not exist. Existing ones are left as
    /// they are, with whatever third-party output they hold.
    pub fn ensure_slot_targets(&self, count: usize) -> Result<()> {
        for n in 0..count {
            make_target_dir(&self.slot_target(n))?;
        }
        Ok(())
    }

    /// Readies slot `n`'s target directory for one command and returns it. A directory that holds more than
    /// `max_bytes` (allocated size, each hard-linked file once) is deleted whole and made again empty, so the
    /// next build in it is cold; one at or under the limit is kept as it is. A directory that does not exist is
    /// made empty. The bytes of a deleted directory are in [`PreparedSlot::deleted_bytes`].
    pub fn prepare_slot_target(&self, n: usize, max_bytes: u64) -> Result<PreparedSlot> {
        let dir = self.slot_target(n);
        let size = allocated_bytes(&dir);
        let mut deleted_bytes = None;
        if size > max_bytes {
            (self.remover)(&dir).with_context(|| format!("removing {}", dir.display()))?;
            deleted_bytes = Some(size);
        }
        make_target_dir(&dir)?;
        Ok(PreparedSlot { dir, deleted_bytes })
    }

    /// Deletes slot `n`'s target directory and makes it again, empty. Used when its content cannot be trusted
    /// (cleaning the workspace crates out of it failed).
    pub fn reset_slot_target(&self, n: usize) -> Result<()> {
        let dir = self.slot_target(n);
        if dir.exists() {
            (self.remover)(&dir).with_context(|| format!("removing {}", dir.display()))?;
        }
        make_target_dir(&dir)
    }

    /// Removes a closed job's snapshots and build directories, keeping nothing that matters. Call it only
    /// after the closing commit has succeeded. It measures the directory's allocated size just before
    /// removal and returns it with the error, if any; the caller reports both with [`report_clean`].
    pub fn clean_job(&self, job: &JobId) -> CleanReport {
        let dir = self.job_dir(job);
        let bytes = allocated_bytes(&dir);
        match (self.remover)(&dir) {
            Ok(()) => CleanReport { bytes, error: None },
            Err(e) => CleanReport {
                bytes: 0,
                error: Some((dir, e.to_string())),
            },
        }
    }
}

/// The first line of the `CACHEDIR.TAG` file cargo writes into a target directory it creates.
const CACHEDIR_SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";

/// Makes `dir` (and its parents) when it does not exist, with the `CACHEDIR.TAG` file cargo expects. Cargo
/// writes that file only into a target directory it creates itself, and `cargo clean` refuses a directory
/// without it ("missing or invalid `CACHEDIR.TAG` file"), so a directory made here must carry it.
fn make_target_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let tag = dir.join("CACHEDIR.TAG");
    if !tag.exists() {
        std::fs::write(
            &tag,
            format!(
                "{CACHEDIR_SIGNATURE}\n# This file is a cache directory tag created by Athena for a build slot.\n\
                 # For information about cache directory tags see https://bford.info/cachedir/\n"
            ),
        )
        .with_context(|| format!("writing {}", tag.display()))?;
    }
    Ok(())
}

/// A build slot's target directory, ready for one command ([`StateDir::prepare_slot_target`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedSlot {
    /// `<state>/build-slots/<n>/target`.
    pub dir: PathBuf,
    /// The size of the directory that was deleted because it was over the limit; `None` when it was kept.
    pub deleted_bytes: Option<u64>,
}

/// What a job's producer owns on disk while it runs: its worktree ([`StateDir::work_dir`]) and its build
/// directory ([`StateDir::produce_dir`], the producer's `CARGO_TARGET_DIR`).
///
/// The worktree is the producer's isolated checkout of the base commit: a one-commit repository of its own,
/// made by `Snapshot::create`, not a linked `git worktree` of the user's repository. A linked worktree shares
/// the object store, the refs and the history, so the producer could read what the snapshot keeps out of its
/// reach (history, `records/`, private files).
///
/// [`StateDir::job_worktree`] clears both directories when it makes the guard, so a producer never starts on
/// the leftover of an earlier run, and dropping the guard removes both again, so every way out of the run
/// (a verdict, a stop, an error) leaves neither behind. A removal that fails is left to the job's closing
/// cleanup ([`StateDir::clean_job`]). A worktree kept on purpose (a timed-out producer's work) was moved out
/// before the guard drops.
#[derive(Debug)]
pub struct JobWorktree {
    state: StateDir,
    job: JobId,
}

impl JobWorktree {
    fn remove(&self) {
        for dir in [
            self.state.work_dir(&self.job),
            self.state.produce_dir(&self.job),
        ] {
            if dir.exists() {
                let _ = (self.state.remover)(&dir);
            }
        }
        // `remove_dir` removes only an empty directory: the checks' own build directory stays.
        let _ = std::fs::remove_dir(self.state.job_dir(&self.job).join("target"));
    }
}

impl Drop for JobWorktree {
    fn drop(&mut self) {
        self.remove();
    }
}

/// The stage a job had reached when it stopped, which `athena retry` resumes at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResumeStage {
    /// The candidate was built; the checks had not all passed.
    Checks,
    /// Every check passed; the verifier had not run.
    Verifier,
}

/// What a retry needs to resume a job from its built candidate without a planner or a producer run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeMark {
    pub stage: ResumeStage,
    /// The job's base (prediction) commit, which the candidate's commit sits on.
    pub base_commit: String,
    pub candidate: Candidate,
    /// The check results, recorded once the stage is [`ResumeStage::Verifier`]; empty before.
    pub check_runs: Vec<CheckRun>,
    /// What the producer's report still lacked after its send-back, as the verifier is told.
    pub report_gaps: Vec<String>,
    /// The criteria the producer left to Athena's checks.
    pub left_criteria: Vec<String>,
}

/// How a job directory is removed.
pub type Remover = fn(&Path) -> std::io::Result<()>;

/// How free disk space, in bytes, is read for the disk that holds a path.
pub type FreeSpace = fn(&Path) -> std::io::Result<u64>;

/// What removing a closed job's directory freed, or why it could not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanReport {
    /// Allocated bytes of the removed directory; 0 when removal failed.
    pub bytes: u64,
    /// The path that could not be removed, and the system's message.
    pub error: Option<(PathBuf, String)>,
}

/// Tells the user what removing a closed job's directory freed, or that it could not be removed. A failed
/// removal never claims space.
pub fn report_clean(ui: &dyn crate::Ui, report: &CleanReport) {
    match &report.error {
        None => ui.line(&format!("reclaimed {}", format_bytes(report.bytes))),
        Some((path, why)) => ui.line(&format!(
            "warning: could not remove {}: {why}",
            path.display()
        )),
    }
}

/// `bytes` in decimal units with one decimal place: B, KB, MB, GB, TB.
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

/// The space `path` occupies on disk: every directory, file and symlink under it (symlinks are not
/// followed) counted by allocated blocks, with each hard-linked file counted once. Unreadable entries add
/// nothing. A missing path is 0.
pub fn allocated_bytes(path: &Path) -> u64 {
    let mut seen = std::collections::HashSet::new();
    let mut total = 0;
    walk_allocated(path, &mut seen, &mut total);
    total
}

fn walk_allocated(path: &Path, seen: &mut std::collections::HashSet<(u64, u64)>, total: &mut u64) {
    use std::os::unix::fs::MetadataExt;
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    if seen.insert((meta.dev(), meta.ino())) {
        *total += meta.blocks() * 512;
    }
    if meta.is_dir()
        && let Ok(entries) = std::fs::read_dir(path)
    {
        for entry in entries.flatten() {
            walk_allocated(&entry.path(), seen, total);
        }
    }
}

fn collect(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect(base, &path, out)?;
        } else {
            let relative = path
                .strip_prefix(base)
                .expect("under base")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((relative, std::fs::read(&path)?));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Said(Mutex<Vec<String>>);

    impl crate::Ui for Said {
        fn line(&self, text: &str) {
            self.0.lock().unwrap().push(text.to_string());
        }
    }

    fn job() -> JobId {
        JobId::parse("20261023-181804-j42y").unwrap()
    }

    fn blocks(path: &Path) -> u64 {
        std::fs::symlink_metadata(path).unwrap().blocks() * 512
    }

    #[test]
    fn the_live_work_tree_is_under_the_job_directory_and_not_the_kept_one() {
        let state = StateDir::new(PathBuf::from("/state"));
        let work = state.work_dir(&job());
        assert_eq!(work, state.job_dir(&job()).join("work"));
        assert_eq!(work, PathBuf::from("/state/jobs/20261023-181804-j42y/work"));
        assert_ne!(work, state.kept_work_dir(&job()));
    }

    #[test]
    fn stage_names_are_lowercase_and_match_their_serialized_form() {
        for stage in [
            Stage::Producer,
            Stage::Checks,
            Stage::Verifier,
            Stage::Landing,
        ] {
            assert_eq!(
                serde_json::to_string(&stage).unwrap(),
                format!("\"{}\"", stage.as_str())
            );
        }
    }

    #[test]
    fn format_bytes_uses_decimal_units() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(999), "999 B");
        assert_eq!(format_bytes(4096), "4.1 KB");
        assert_eq!(format_bytes(5_500_000), "5.5 MB");
        assert_eq!(format_bytes(11_400_000_000), "11.4 GB");
        assert_eq!(format_bytes(2_000_000_000_000), "2.0 TB");
        assert_eq!(format_bytes(5_000_000_000_000_000), "5000.0 TB");
    }

    #[test]
    fn cleaning_removes_the_directory_and_reports_its_allocated_size_once_per_hard_link() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let dir = state.job_dir(&job());
        std::fs::create_dir_all(dir.join("target/debug")).unwrap();
        std::fs::create_dir_all(dir.join("live")).unwrap();
        std::fs::write(dir.join("job.lock"), b"").unwrap();
        std::fs::write(dir.join("live/x"), vec![1u8; 20_000]).unwrap();
        std::fs::write(dir.join("target/debug/a"), vec![2u8; 100_000]).unwrap();
        std::fs::hard_link(dir.join("target/debug/a"), dir.join("target/debug/b")).unwrap();
        std::os::unix::fs::symlink("/", dir.join("target/link")).unwrap();

        let expected = [
            dir.clone(),
            dir.join("target"),
            dir.join("target/debug"),
            dir.join("live"),
            dir.join("job.lock"),
            dir.join("live/x"),
            dir.join("target/debug/a"),
            dir.join("target/link"),
        ]
        .iter()
        .map(|p| blocks(p))
        .sum::<u64>();
        assert!(expected >= 120_000, "the planted files are counted");

        let report = state.clean_job(&job());
        assert_eq!(report.error, None);
        assert_eq!(report.bytes, expected);
        assert!(!dir.exists());
    }

    #[test]
    fn slot_target_directories_outlive_jobs_and_are_made_once() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        assert_eq!(
            state.slot_target(1),
            temp.path().join("build-slots").join("1").join("target")
        );
        assert!(!state.build_slots_dir().exists(), "asking creates nothing");
        state.ensure_slot_targets(2).unwrap();
        assert!(state.slot_target(0).is_dir() && state.slot_target(1).is_dir());
        assert!(!state.slot_target(2).exists());
        std::fs::write(state.slot_target(0).join("kept"), b"third party").unwrap();
        // Making them again leaves content alone, and closing a job removes none of them.
        state.ensure_slot_targets(2).unwrap();
        std::fs::create_dir_all(state.job_dir(&job())).unwrap();
        assert!(state.clean_job(&job()).error.is_none());
        assert!(state.slot_target(0).join("kept").is_file());
    }

    #[test]
    fn a_slot_target_over_its_limit_is_deleted_and_made_empty_and_one_under_it_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let dir = state.slot_target(0);
        std::fs::create_dir_all(dir.join("debug/deps")).unwrap();
        std::fs::write(dir.join("debug/deps/libbig.rlib"), vec![9u8; 200_000]).unwrap();
        let size = allocated_bytes(&dir);
        assert!(size >= 200_000, "{size}");

        // At the limit it is kept: only a directory over the limit goes.
        let kept = state.prepare_slot_target(0, size).unwrap();
        assert_eq!(kept.dir, dir);
        assert_eq!(kept.deleted_bytes, None);
        assert!(dir.join("debug/deps/libbig.rlib").is_file());

        // Making the directory ready added its tag file, so measure again.
        let size = allocated_bytes(&dir);
        let rebuilt = state.prepare_slot_target(0, size - 1).unwrap();
        assert_eq!(rebuilt.deleted_bytes, Some(size));
        assert!(dir.is_dir(), "made again for the next build");
        // Empty but for the tag file `cargo clean` needs, which cargo itself writes only into a directory it makes.
        let left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["CACHEDIR.TAG"], "and empty");
        assert!(
            std::fs::read_to_string(dir.join("CACHEDIR.TAG"))
                .unwrap()
                .starts_with(CACHEDIR_SIGNATURE)
        );

        // A slot that was never used is made empty.
        let fresh = state.prepare_slot_target(3, 1_000).unwrap();
        assert_eq!(fresh.deleted_bytes, None);
        assert!(fresh.dir.is_dir());
    }

    #[test]
    fn a_failed_removal_names_the_path_and_claims_no_space() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        // A regular file where the directory should be cannot be removed as a tree.
        let path = state.job_dir(&job());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, vec![0u8; 10_000]).unwrap();
        let report = state.clean_job(&job());
        let (failed, _) = report.error.clone().expect("removal fails");
        assert_eq!(failed, path);
        assert_eq!(report.bytes, 0);
        let ui = Said::default();
        report_clean(&ui, &report);
        let said = ui.0.lock().unwrap().clone();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].starts_with("warning: could not remove "),
            "{said:?}"
        );
        assert!(said[0].contains(&path.display().to_string()), "{said:?}");
        assert!(!said[0].contains("reclaimed"));
    }

    #[test]
    fn an_injected_remover_failure_is_reported_and_a_success_reports_reclaimed() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf()).with_remover(|_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "injected",
            ))
        });
        std::fs::create_dir_all(state.job_dir(&job())).unwrap();
        let report = state.clean_job(&job());
        assert!(report.error.as_ref().unwrap().1.contains("injected"));
        assert!(state.job_dir(&job()).exists());

        let ok = StateDir::new(temp.path().to_path_buf());
        let report = ok.clean_job(&job());
        let ui = Said::default();
        report_clean(&ui, &report);
        let said = ui.0.lock().unwrap().clone();
        assert_eq!(
            said,
            vec![format!("reclaimed {}", format_bytes(report.bytes))]
        );
        assert!(!ok.job_dir(&job()).exists());
    }

    #[test]
    fn removing_the_producer_build_directory_keeps_the_rest_of_target() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let dir = state.job_dir(&job());
        std::fs::create_dir_all(dir.join("target/produce/debug")).unwrap();
        std::fs::create_dir_all(dir.join("target/verify")).unwrap();
        std::fs::write(dir.join("target/produce/debug/big"), vec![1u8; 50_000]).unwrap();
        std::fs::write(dir.join("target/verify/keep"), b"x").unwrap();

        let freed = state.remove_produce(&job()).unwrap();
        assert!(freed >= 50_000, "{freed}");
        assert!(!state.produce_dir(&job()).exists());
        assert!(dir.join("target/verify/keep").exists());
        // Nothing to remove is not an error.
        assert_eq!(state.remove_produce(&job()), Ok(0));
    }

    fn mark(stage: ResumeStage) -> ResumeMark {
        ResumeMark {
            stage,
            base_commit: "a".repeat(40),
            candidate: Candidate {
                job: job(),
                base_commit: "a".repeat(40),
                base_fingerprint: None,
                previous_job: None,
                candidate_commit: Some("b".repeat(40)),
                candidate_tree: Some("c".repeat(40)),
                changes: Vec::new(),
                fingerprint: Some("f".repeat(64)),
                violations: Vec::new(),
                producer_report: None,
            },
            check_runs: Vec::new(),
            report_gaps: vec!["a gap".into()],
            left_criteria: Vec::new(),
        }
    }

    #[test]
    fn a_resume_mark_round_trips_and_removing_it_removes_its_directory() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        assert_eq!(state.read_resume(&job()), None);
        state
            .write_resume(&job(), &mark(ResumeStage::Checks))
            .unwrap();
        assert_eq!(state.read_resume(&job()), Some(mark(ResumeStage::Checks)));
        // A later write replaces it.
        state
            .write_resume(&job(), &mark(ResumeStage::Verifier))
            .unwrap();
        assert_eq!(
            state.read_resume(&job()).unwrap().stage,
            ResumeStage::Verifier
        );
        // It lies outside the job directory, so cleaning the job keeps it.
        std::fs::create_dir_all(state.job_dir(&job())).unwrap();
        assert_eq!(state.clean_job(&job()).error, None);
        assert!(state.read_resume(&job()).is_some());
        state.remove_resume(&job());
        assert_eq!(state.read_resume(&job()), None);
        assert!(!state.resume_file(&job()).parent().unwrap().exists());
        assert!(!temp.path().join("kept").exists(), "nothing else is kept");
    }

    fn plant(state: &StateDir, id: &JobId, subdirs: &[&str]) {
        for sub in subdirs {
            let dir = state.job_dir(id).join(sub);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("file"), b"x").unwrap();
        }
    }

    #[test]
    fn a_job_worktree_clears_a_stale_start_and_removes_both_directories_when_dropped() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        plant(
            &state,
            &job(),
            &["work", "target/produce", "target/check", "live"],
        );

        let guard = state.job_worktree(&job());
        // The leftover of an earlier run is gone at the start; nothing else of the job is touched.
        assert!(!state.work_dir(&job()).exists());
        assert!(!state.produce_dir(&job()).exists());
        assert!(state.job_dir(&job()).join("target/check/file").exists());
        assert!(state.live_dir(&job()).join("file").exists());

        // The producer's work, as it makes it.
        plant(&state, &job(), &["work", "target/produce"]);
        drop(guard);
        assert!(!state.work_dir(&job()).exists());
        assert!(!state.produce_dir(&job()).exists());
        assert!(
            state.job_dir(&job()).join("target/check/file").exists(),
            "the checks' build directory is not the producer's"
        );
    }

    #[test]
    fn a_job_worktree_is_removed_on_an_early_return_with_an_error() {
        fn produce(state: &StateDir, id: &JobId) -> Result<()> {
            let _worktree = state.job_worktree(id);
            plant(state, id, &["work", "target/produce"]);
            anyhow::bail!("the run stopped part way");
        }
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        assert!(produce(&state, &job()).is_err());
        assert!(!state.work_dir(&job()).exists());
        assert!(!state.produce_dir(&job()).exists());
        assert!(
            !state.job_dir(&job()).join("target").exists(),
            "an empty build parent goes too"
        );
    }

    #[test]
    fn the_slots_directory_is_under_the_state_root() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        assert_eq!(state.slots_dir(), temp.path().join("slots"));
        assert!(!state.slots_dir().exists(), "asking creates nothing");
    }

    #[test]
    fn the_build_folder_slot_has_its_own_directory_apart_from_the_check_slots() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        assert_eq!(state.build_folder_dir(), temp.path().join("build-folder"));
        assert_eq!(
            state.build_folder_holder_file(),
            temp.path().join("build-folder").join("holder")
        );
        assert_ne!(state.build_folder_dir(), state.slots_dir());
        assert!(!state.build_folder_dir().exists(), "asking creates nothing");
    }

    #[test]
    fn the_job_lock_probe_sees_a_held_lock_and_creates_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        // No lock file: not held, and the probe does not create one (or the job's directory).
        assert!(!state.job_lock_held(&job()));
        assert!(!state.job_dir(&job()).exists());

        std::fs::create_dir_all(state.job_dir(&job())).unwrap();
        assert!(!state.job_lock_held(&job()));
        assert!(!state.job_dir(&job()).join("job.lock").exists());

        let held = state.try_lock_job(&job()).unwrap().expect("lock is free");
        assert!(state.job_lock_held(&job()));
        // The probe let go: the holder still holds, and nobody else could take it.
        assert!(state.job_lock_held(&job()));
        assert!(state.try_lock_job(&job()).unwrap().is_none());
        drop(held);
        assert!(!state.job_lock_held(&job()));
        assert!(
            state.try_lock_job(&job()).unwrap().is_some(),
            "a probe leaves the lock free"
        );
    }

    #[test]
    fn working_copy_marker_is_free_when_nothing_holds_it() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        assert_eq!(state.working_copy_holder(), None);
        assert!(
            !temp.path().join("working-copy.lock").exists(),
            "the probe creates nothing"
        );
        state.refuse_if_working_copy_held("focus").unwrap();
    }

    #[test]
    fn working_copy_marker_names_the_holder_while_held() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let held = state
            .hold_working_copy("landing of job 20261023-181804-j42y")
            .unwrap();
        let holder = state.working_copy_holder().expect("held");
        assert!(holder.starts_with("landing of job 20261023-181804-j42y"));
        assert!(holder.contains(&std::process::id().to_string()));
        // The probe let go: the holder still holds and the answer does not change.
        assert_eq!(state.working_copy_holder(), Some(holder));
        drop(held);
    }

    #[test]
    fn working_copy_marker_is_free_after_release_and_a_stale_file_is_ignored() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let held = state.hold_working_copy("landing of job old").unwrap();
        drop(held);
        let file = temp.path().join("working-copy.lock");
        assert!(
            std::fs::read_to_string(&file).unwrap().contains("old"),
            "the text of a released marker stays in the file"
        );
        assert_eq!(state.working_copy_holder(), None);
        state.refuse_if_working_copy_held("focus").unwrap();
        // A new holder replaces the old text.
        let held = state.hold_working_copy("landing of job new").unwrap();
        let holder = state.working_copy_holder().unwrap();
        assert!(
            holder.contains("new") && !holder.contains("old"),
            "{holder}"
        );
        drop(held);
    }

    #[test]
    fn working_copy_refusal_names_the_holder_and_says_nothing_was_written() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let held = state
            .hold_working_copy("landing of job 20261023-181804-j42y")
            .unwrap();
        let error = state
            .refuse_if_working_copy_held("focus")
            .unwrap_err()
            .to_string();
        assert!(error.contains("`athena focus`"), "{error}");
        assert!(
            error.contains("landing of job 20261023-181804-j42y"),
            "{error}"
        );
        assert!(error.contains("nothing was written"), "{error}");
        drop(held);
        state.refuse_if_working_copy_held("focus").unwrap();
    }

    #[test]
    fn only_a_locked_job_with_a_work_tree_or_build_directory_is_in_flight() {
        let temp = tempfile::tempdir().unwrap();
        let state = StateDir::new(temp.path().to_path_buf());
        let ids: Vec<JobId> = (1..=5)
            .map(|n| JobId::parse(&format!("20261026-00{n:02}00-aaa{n}")).unwrap())
            .collect();
        let (me, running, building, leftover, bare) = (&ids[0], &ids[1], &ids[2], &ids[3], &ids[4]);
        plant(&state, me, &["work"]);
        plant(&state, running, &["work"]);
        plant(&state, building, &["target/produce"]);
        plant(&state, leftover, &["work", "target/produce"]);
        plant(&state, bare, &["live"]);
        let _me = state.try_lock_job(me).unwrap().unwrap();
        let _a = state.try_lock_job(running).unwrap().unwrap();
        let _b = state.try_lock_job(building).unwrap().unwrap();
        let _c = state.try_lock_job(bare).unwrap().unwrap();
        // `leftover` has directories but its process is gone: no lock is held.
        drop(state.try_lock_job(leftover).unwrap().unwrap());

        assert_eq!(
            state.other_jobs_in_flight(me),
            vec![running.clone(), building.clone()],
            "not the asking job, not a dead job's leftover, not a locked job with no producer directory"
        );
    }
}
