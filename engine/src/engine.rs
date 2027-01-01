//! The loop that takes jobs from the queue and brings each one, step by step, to an end.
//!
//! Every step follows the same pattern: the step to do is in `job.json` before it begins; it can be begun again
//! after a crash at any point; and only when it is through is the next step written down.

use crate::agent::{self, Call, Role};
use crate::config::{HostKind, Owner, Settings};
use crate::git::{Git, Merge, remove_locks};
use crate::home::{Home, remove_dir};
use crate::host::{GitHub, Host, Landing, Local, Place};
use crate::job::{self, Ask, Failure, From, Job, Stage, State, Version, WorkReply, WorkStatus, event};
use crate::outage::Outage;
use crate::publish::{Leak, Outgoing, Publisher, added_by, lines};
use crate::{Bug, Stop, prompts, versions};
use anyhow::{Context, Result, bail};
use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// So many failed attempts at one ask, and a person is asked.
pub const ATTEMPTS: u32 = 3;

pub struct Engine {
    pub home: Home,
    pub owner: Owner,
    pub git: Git,
    pub publisher: Publisher,
    host: Box<dyn Host>,
    /// Set when this run has installed an engine that should take over.
    pub new_engine: AtomicBool,
}

/// How a run ended.
pub enum Ran {
    QueueEmpty,
    OneJob,
    /// A new engine was installed and should take over.
    NewEngine,
}

impl Engine {
    /// The caller holds the lock of `home`, so nobody else is using the repositories in it.
    pub fn open(home: Home) -> Result<Engine> {
        let owner = Owner::load(&home)?;
        let host: Box<dyn Host> = match owner.host {
            HostKind::Github => Box::new(GitHub::new(&owner.repo)?),
            HostKind::Local => Box::new(Local { checks: owner.local_check.clone() }),
        };
        for repository in [home.mirror(), home.notebook().join(".git")] {
            remove_locks(&repository)?;
        }
        let git = Git::mirror(home.mirror())?;
        let publisher = Publisher::new(&home, &owner)?;
        Ok(Engine { home, owner, git, publisher, host, new_engine: AtomicBool::new(false) })
    }

    pub fn place(&self) -> Place<'_> {
        Place { git: &self.git, publisher: &self.publisher, url: &self.owner.repo, target: &self.owner.branch }
    }

    pub fn event(&self, job: &Job, name: &str, details: Value) -> Result<()> {
        event(&self.home, &job.id, name, details)
    }

    pub fn run(&self, once: bool) -> Result<Ran> {
        versions::report_broken(self)?;
        while let Some(mut job) = self.next()? {
            // Finishing off what has already landed does not count as working on a job.
            let counts = !job.state.is_over();
            self.advance(&mut job)?;
            if once && counts {
                return Ok(Ran::OneJob);
            }
            if self.new_engine.load(Ordering::Relaxed) {
                return Ok(Ran::NewEngine);
            }
        }
        Ok(Ran::QueueEmpty)
    }

    /// Unfinished steps first, then repairs made by the investigator, then the user's asks, then the rest.
    fn next(&self) -> Result<Option<Job>> {
        let jobs = job::all(&self.home)?;
        let at_rest =
            |id: &String| jobs.iter().all(|(_, job)| job.id != *id || job.rests() && job.state != State::Queued);
        let rank = |ask: &Ask, job: &Job| match job.state {
            _ if job.state.is_over() && !job.rests() => Some(0),
            _ if !job.rests() => Some(1),
            State::Queued if !job.waits_for.as_ref().is_none_or(at_rest) => None,
            State::Queued if job.ahead => Some(2),
            State::Queued if ask.from == From::User => Some(3),
            State::Queued => Some(4),
            _ => None,
        };
        let ready = jobs.iter().filter_map(|(ask, job)| Some((rank(ask, job)?, job)));
        // `min_by_key` takes the first of equals, and the list is oldest first.
        Ok(ready.min_by_key(|(rank, _)| *rank).map(|(_, job)| job.clone()))
    }

    /// Takes a job through its steps until it rests.
    pub fn advance(&self, job: &mut Job) -> Result<()> {
        // Kept apart from the job, so that what a step saves no longer says that it waits.
        let mut last_wait = job.waiting.take();
        while job.state == State::Queued {
            if let Err(error) = self.begin(job) {
                self.wait_out(job, &mut last_wait, error)?;
            }
        }
        while !job.rests() {
            let stage = job.stage;
            let done = match stage {
                Stage::Clone => self.clone_repo(job),
                Stage::Work => self.work(job),
                Stage::Check => self.check(job),
                Stage::Land => self.land(job),
                Stage::Investigate => self.investigate(job),
                Stage::Act => self.act(job),
                Stage::Undo => self.undo(job),
                Stage::Notebook => self.write_notebook(job),
                Stage::Upgrade => versions::upgrade(self, job),
                Stage::Done => Ok(()),
            };
            let Err(error) = done else {
                last_wait = None;
                continue;
            };
            let Err(error) = self.wait_out(job, &mut last_wait, error) else { continue };
            if error.is::<Stop>() || error.is::<Bug>() {
                return Err(error);
            }
            let what = format!("{error:#}");
            match stage {
                // Nothing but this machine is in the way. The next run tries the same step again.
                Stage::Act => return Err(error.context(format!("cannot follow the investigation of {}", job.id))),
                Stage::Land if job.commit.is_some() => {
                    return Err(error.context(format!("{} has landed, but that could not be written down", job.id)));
                }
                Stage::Clone | Stage::Work | Stage::Check | Stage::Land => self.fail(job, &what)?,
                // Whatever goes wrong after the work is done must not undo it. It is written down, and the job goes on.
                Stage::Investigate => self.investigated_without_result(job, &what)?,
                Stage::Undo => self.cannot_undo(job, &what)?,
                Stage::Notebook | Stage::Upgrade | Stage::Done => {
                    self.event(job, "problem", json!({"step": stage, "what": what}))?;
                    job.stage = if stage == Stage::Notebook { Stage::Upgrade } else { Stage::Done };
                    job.save(&self.home)?;
                }
            }
        }
        Ok(())
    }

    fn begin(&self, job: &mut Job) -> Result<()> {
        // Before anything is written: settings the engine refuses leave the queue as it is.
        if job.stage == Stage::Clone {
            let tip = self.place().fetch_target()?;
            self.settings_at(&tip)?;
            job.start = Some(tip);
            job.attempt += 1;
            (job.round, job.turn, job.version) = (0, job.turn + 1, None);
        }
        job.state = State::Working;
        job.started.get_or_insert_with(Timestamp::now);
        self.event(job, "started", json!({"attempt": job.attempt}))?;
        job.save(&self.home)
    }

    pub fn settings_at(&self, commit: &str) -> Result<Settings> {
        let text = self.git.file(commit, "small.toml")?;
        Settings::parse(&text.with_context(|| format!("there is no small.toml on {}", self.owner.branch))?)
    }

    pub fn settings(&self, job: &Job) -> Result<Settings> {
        match &job.start {
            Some(start) => self.settings_at(start),
            None => self.settings_at(&self.place().fetch_target()?),
        }
    }

    /// One agent call, with its reply read into the form the engine expects.
    pub fn ask_agent<T: DeserializeOwned>(
        &self,
        settings: &Settings,
        call: Call,
        tick: &mut dyn FnMut(),
    ) -> Result<(T, String)> {
        let role = call.role;
        let reply = agent::call(&self.home, &self.owner, settings, call, tick)?;
        let value = serde_json::from_value(reply.value)
            .with_context(|| format!("the {} replied in a form nobody agreed on", role.name()))?;
        Ok((value, reply.session))
    }

    /// Ends this attempt. The investigator looks at it next, except that a repair is investigated only once.
    /// When the engine itself is in doubt, it gives up its place, and the ask runs again under the last good one.
    pub fn fail(&self, job: &mut Job, what: &str) -> Result<()> {
        if job.stage == Stage::Work {
            self.keep_work(job);
        }
        let stage = serde_json::to_value(job.stage)?.as_str().unwrap_or_default().to_owned();
        self.event(job, "failed", json!({"step": stage, "what": what}))?;
        if let Some(doubt) = versions::in_doubt(&self.home, &job.id, what)? {
            job.state = State::Queued;
            job.stage = Stage::Clone;
            job.save(&self.home)?;
            return Err(doubt.into());
        }
        job.failures += 1;
        job.state = State::Failed;
        job.failure = Some(Failure { stage, what: what.to_owned(), at: Timestamp::now() });
        job.finding = None;
        job.stage = if job.is_repair(&self.home)? && job.failures > 1 { Stage::Act } else { Stage::Investigate };
        job.save(&self.home)
    }

    /// What the worker had done when it failed: everything if possible, or else what it committed, or else what was seen
    /// last, which may be from before this step.
    fn keep_work(&self, job: &mut Job) {
        let repo = self.repo(job);
        let kept = self.git.snapshot(&repo, &job.id).or_else(|_| self.git.take_over_head(&repo));
        if let Ok(commit) = kept.or_else(|_| self.git.commit(&format!("refs/small/{}", job.id))) {
            job.snapshot = Some(commit);
        }
    }

    fn repo(&self, job: &Job) -> PathBuf {
        self.home.job(&job.id).join("repo")
    }

    pub fn origin(&self) -> String {
        format!("refs/remotes/origin/{}", self.owner.branch)
    }

    fn clone_repo(&self, job: &mut Job) -> Result<()> {
        let start = job.start.clone().ok_or_else(|| Bug("a job was started without a commit to start from".into()))?;
        // Work from an attempt that failed stays within reach of the next.
        if let Some(snapshot) = &job.snapshot {
            self.git.run(&["update-ref", &format!("refs/small/{}-attempt-{}", job.id, job.attempt - 1), snapshot])?;
        }
        let mut others = vec![(self.origin(), start.as_str())];
        let kept: Vec<(String, String)> = (1..job.attempt)
            .filter_map(|n| {
                let commit = self.git.commit(&format!("refs/small/{}-attempt-{n}", job.id)).ok()?;
                Some((format!("refs/heads/attempt-{n}"), commit))
            })
            .collect();
        others.extend(kept.iter().map(|(name, commit)| (name.clone(), commit.as_str())));
        self.git.clone_for_agent(&self.repo(job), &format!("small/{}", job.id), &start, &others)?;
        // What was seen of the attempt before does not count as seen of this one.
        self.git.run(&["update-ref", &format!("refs/small/{}", job.id), &start])?;
        (job.snapshot, job.session, job.message, job.reply) = (None, None, None, None);
        job.asked_to_remove_secret = false;
        job.stage = Stage::Work;
        job.save(&self.home)
    }

    fn work(&self, job: &mut Job) -> Result<()> {
        let settings = self.settings(job)?;
        let ask = job.ask(&self.home)?;
        let sources = self.sources(job, &settings)?;
        let notebook = self.notebook_text()?;
        let mut prompt = prompts::worker(&ask, job, &self.owner.branch, &notebook, &sources);
        if let Some(message) = &job.message {
            prompt += &format!(
                "\n## Where the work stands\n\nYou have worked on this before; your clone holds the work.\n\n{message}\n"
            );
        }
        let repo = self.repo(job);
        let call = Call {
            job: &job.id,
            role: Role::Worker,
            step: job.turn.to_string(),
            dir: &repo,
            prompt,
            resume: job.session.clone().zip(job.message.clone()),
            schema: prompts::worker_reply(),
            readable: vec![self.home.sources()],
        };
        let mut saved = String::new();
        let mut save = || match self.save_work_in_progress(job, &saved) {
            Ok(commit) => saved = commit,
            Err(error) => {
                let note = json!({"what": format!("{error:#}")});
                drop(self.event(job, "work_in_progress_not_pushed", note));
            }
        };
        let (reply, session): (WorkReply, String) = self.ask_agent(&settings, call, &mut save)?;
        job.snapshot = Some(self.git.snapshot(&repo, &job.id)?);
        job.session = Some(session);
        job.message = None;
        job.reply = Some(reply.clone());
        self.event(
            job,
            "worked",
            json!({"status": reply.status, "understood": reply.understood, "summary": reply.summary}),
        )?;
        match reply.status {
            WorkStatus::Stuck => bail!("the worker is stuck: {} {}", reply.summary, reply.unsure),
            WorkStatus::Question => {
                job.state = State::NeedsYou;
                job.note = format!("It asks: {}", reply.question);
                job.question = Some(reply.question);
            }
            WorkStatus::Done => {
                job.state = State::Checking;
                job.stage = Stage::Check;
                (job.version, job.tests, job.review) = (None, None, None);
            }
        }
        job.save(&self.home)
    }

    /// GitHub runs the workflows of a commit as soon as it is pushed, with the rights they ask for. So a change to
    /// anything in `.github` stays on this machine until the reviewer has passed it.
    fn changes_workflows(&self, base: &str, commit: &str) -> Result<bool> {
        Ok(self.git.changed_paths(base, commit)?.iter().any(|path| path.split('/').next() == Some(".github")))
    }

    /// Pushes the work so far to `wip/<id>`, as one commit, so that a lost machine loses little.
    fn save_work_in_progress(&self, job: &Job, saved: &str) -> Result<String> {
        let snapshot = self.git.snapshot(&self.repo(job), &job.id)?;
        let tree = self.git.tree(&snapshot)?;
        let target = format!("refs/heads/{}", self.owner.branch);
        let base = self.git.run(&["merge-base", &snapshot, &target])?;
        if tree == saved || tree == self.git.tree(&base)? || self.changes_workflows(&base, &snapshot)? {
            return Ok(tree);
        }
        let commit = self.git.commit_tree(&tree, &[&base], &format!("Work in progress on {}", job.id))?;
        let branch = format!("wip/{}", job.id);
        self.publisher.send(Outgoing::Push {
            git: &self.git,
            commit: &commit,
            public: Some(&base),
            branch: &branch,
            force: true,
        })?;
        Ok(tree)
    }

    /// Sends the worker back to its open session with something to put right. That is one more round.
    fn another_round(&self, job: &mut Job, why: &str, message: String) -> Result<()> {
        let rounds = self.settings(job)?.rounds;
        if job.round >= rounds {
            bail!("still not right after {rounds} more rounds: {why}\n\n{message}");
        }
        job.round += 1;
        self.back_to_work(job, why, message)
    }

    fn back_to_work(&self, job: &mut Job, why: &str, message: String) -> Result<()> {
        self.event(job, "sent_back", json!({"round": job.round, "why": why}))?;
        job.turn += 1;
        job.message = Some(message);
        job.state = State::Working;
        job.stage = Stage::Work;
        job.save(&self.home)
    }

    fn check(&self, job: &mut Job) -> Result<()> {
        if job.version.is_none() && !self.make_version(job)? {
            return Ok(());
        }
        let version = job.version.clone().ok_or_else(|| Bug("a version was made but not kept".into()))?;
        let review_first = !job.review.as_ref().is_some_and(job::Review::passes)
            && self.changes_workflows(&version.base, &version.commit)?;
        let test = job.tests.is_none() && version.changes_something && !review_first;
        let (tests, review) = std::thread::scope(|scope| {
            let tests = test.then(|| {
                let (version, branch) = (&version, format!("small/{}", job.id));
                let dir = self.home.job(&job.id).join("tests");
                scope.spawn(move || self.host.test(&self.place(), version, &branch, &dir))
            });
            let review = job.review.is_none().then(|| self.review(job, &version));
            (tests.map(|thread| thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))), review)
        });
        // What did finish is kept even when the other did not.
        if let Some(Ok(tests)) = &tests {
            self.event(job, "tested", json!({"passed": tests.passed, "commit": version.commit}))?;
            job.tests = Some(tests.clone());
        }
        if let Some(Ok(review)) = &review {
            self.event(
                job,
                "reviewed",
                json!({"passed": review.passes(), "evidence": review.evidence, "notes": review.notes}),
            )?;
            job.review = Some(review.clone());
        }
        job.save(&self.home)?;
        tests.transpose().context("the tests could not be run")?;
        review.transpose()?;

        let review = job.review.clone().ok_or_else(|| Bug("a review was made but not kept".into()))?;
        if review_first && review.passes() {
            // The job is still at this step, which runs the tests when it is taken again.
            return Ok(());
        }
        let tests_passed = job.tests.as_ref().is_none_or(|tests| tests.passed);
        if review.passes() && tests_passed {
            job.state = State::Landing;
            job.stage = Stage::Land;
            return job.save(&self.home);
        }
        if !review.passes() {
            job.earlier_findings.push(prompts::findings(&review));
        }
        let why = match (tests_passed, review.passes()) {
            (false, false) => "the tests and the review failed",
            (false, true) => "the tests failed",
            _ if !version.changes_something => {
                "nothing was changed, and the reviewer does not agree that nothing had to be"
            }
            _ => "the review failed",
        };
        let message = prompts::problems(job.tests.as_ref(), job.review.as_ref());
        self.another_round(job, why, message)
    }

    /// Makes the one commit that is tested, reviewed and landed. False when the worker has to do something first.
    fn make_version(&self, job: &mut Job) -> Result<bool> {
        let snapshot = job.snapshot.clone().ok_or_else(|| Bug("the work was finished but not kept".into()))?;
        let reply = job.reply.clone().unwrap_or_default();
        let tip = self.place().fetch_target()?;
        let tree = match self.git.merge(&tip, &snapshot, None)? {
            Merge::Clean(tree) => tree,
            Merge::Conflict(files) => {
                let known = job.start.as_deref().unwrap_or(&tip);
                self.git.hand_over(&self.repo(job), &tip, known, &self.origin())?;
                let why = format!("{} moved and the change no longer fits", self.owner.branch);
                self.another_round(job, &why, prompts::conflict(&self.owner.branch, &files))?;
                return Ok(false);
            }
        };
        let changes_something = tree != self.git.tree(&tip)?;
        let pull_text = self.pull_text(&reply)?;
        let version = self.version(&tree, &tip, &title(&reply), &reply.summary, &pull_text, changes_something)?;
        if changes_something {
            let mut text = added_by(&self.git, &version.commit, Some(&tip))?;
            text.extend(lines("the pull request text", &format!("{}\n{}", version.title, version.pull_text)));
            let leaks = self.publisher.scan(&text)?;
            if !leaks.is_empty() {
                if job.asked_to_remove_secret {
                    return Err(Leak(leaks).into());
                }
                job.asked_to_remove_secret = true;
                let why = Leak(leaks.clone()).to_string();
                self.back_to_work(job, &why, prompts::leak(&leaks))?;
                return Ok(false);
            }
            // Landed like this, they would stop the engine from working at all.
            if let Err(error) = self.settings_at(&version.commit) {
                self.another_round(
                    job,
                    "small.toml is not right",
                    format!("The engine would refuse to run: {error:#}"),
                )?;
                return Ok(false);
            }
        }
        job.version = Some(version);
        job.save(&self.home)?;
        Ok(true)
    }

    /// The title and the summary are the worker's to get right. In the rest, what may not be published is taken out.
    fn pull_text(&self, reply: &WorkReply) -> Result<String> {
        let mut text = String::new();
        for (name, words) in [("Understood as:", &reply.understood), ("How to tell it worked:", &reply.how_to_tell)] {
            text += &format!("**{name}** {}\n\n", self.publisher.withhold(words)?);
        }
        text += &format!("{}\n\n", reply.summary);
        if !reply.unsure.trim().is_empty() {
            text += &format!("**Not sure about:** {}\n\n", self.publisher.withhold(&reply.unsure)?);
        }
        Ok(text)
    }

    pub fn version(
        &self,
        tree: &str,
        base: &str,
        title: &str,
        summary: &str,
        pull_text: &str,
        changes_something: bool,
    ) -> Result<Version> {
        let message = self.with_trailers(summary);
        let commit = self.git.commit_tree(tree, &[base], format!("{title}\n\n{message}").trim_end())?;
        let pull_text = format!("{}\n\n{}", pull_text.trim_end(), self.owner.footer).trim_end().to_owned();
        Ok(Version { commit, base: base.into(), title: title.into(), message, pull_text, changes_something })
    }

    pub fn with_trailers(&self, text: &str) -> String {
        format!("{}\n\n{}", text.trim_end(), self.owner.commit_trailers.join("\n")).trim().to_owned()
    }

    fn land(&self, job: &mut Job) -> Result<()> {
        let version = job.version.clone().ok_or_else(|| Bug("a job came to land without a version".into()))?;
        if version.changes_something {
            match self.land_version(job, &version, &format!("small/{}", job.id))? {
                Some(commit) => {
                    // From here on the job cannot fail any more.
                    job.commit = Some(commit);
                    job.save(&self.home)?;
                }
                None => {
                    // The review still holds; the combined result only has to pass the tests.
                    (job.version, job.tests) = (None, None);
                    job.state = State::Checking;
                    job.stage = Stage::Check;
                    return job.save(&self.home);
                }
            }
            versions::mark_good(&self.home)?;
            self.event(job, "landed", json!({"commit": job.commit, "title": version.title}))?;
        } else {
            job.note = "Nothing needed to change, and the reviewer agrees.".into();
            self.event(job, "dropped", json!({"why": job.note}))?;
        }
        let ask = job.ask(&self.home)?;
        if let Some(undone) = &ask.undoes {
            self.mark_undone(undone, job.commit.clone())?;
        }
        // Found again by their words after a crash, so that none is asked twice.
        let asked: Vec<String> = job::all(&self.home)?
            .into_iter()
            .filter(|(other, _)| other.origin.as_ref() == Some(&job.id))
            .map(|(other, _)| other.words)
            .collect();
        for words in job.reply.iter().flat_map(|reply| &reply.next).filter(|words| !asked.contains(words)) {
            let mut next = Ask::new(words, From::FollowUp, &ask.context);
            next.origin = Some(job.id.clone());
            job::create(&self.home, next, |_| ())?;
        }
        self.finish(job, if job.commit.is_some() { State::Landed } else { State::Dropped })
    }

    /// Lands a version. Nothing when the target branch has moved.
    pub fn land_version(&self, job: &Job, version: &Version, branch: &str) -> Result<Option<String>> {
        let Landing::Landed(commit) = self.host.land(&self.place(), version, branch)? else {
            self.event(job, "target_moved", json!({"from": version.base}))?;
            return Ok(None);
        };
        Ok(Some(commit))
    }

    pub fn test_version(&self, job: &Job, version: &Version, branch: &str) -> Result<crate::job::Tests> {
        self.host.test(&self.place(), version, branch, &self.home.job(&job.id).join("tests"))
    }

    /// The job is over, apart from telling the notebook and, perhaps, installing the engine.
    pub fn finish(&self, job: &mut Job, state: State) -> Result<()> {
        job.state = state;
        job.stage = Stage::Notebook;
        let ended = if state == State::Undone { &mut job.undone } else { &mut job.ended };
        *ended = Some(Timestamp::now());
        job.save(&self.home)
    }

    /// Deletes the job's branches from the remote, and build output and downloads, which are large and can be made
    /// again. Everything else stays.
    pub fn clear_away(&self, job: &Job) -> Result<()> {
        for branch in [format!("small/{}", job.id), format!("small/{}-undo", job.id), format!("wip/{}", job.id)] {
            match self.host.delete_branch(&self.place(), &branch) {
                Ok(()) => (),
                Err(error) if error.is::<Outage>() => return Err(error),
                Err(error) => {
                    self.event(job, "branch_left_behind", json!({"branch": branch, "what": format!("{error:#}")}))?;
                }
            }
        }
        for clone in ["repo", "review", "tests", "investigation", "lesson"] {
            let dir = self.home.job(&job.id).join(clone);
            for large in [dir.join("target"), dir.with_extension("cargo"), dir.with_extension("tmp")] {
                remove_dir(&large)?;
            }
        }
        Ok(())
    }

    /// Fetches each source once at its pinned commit, and describes them for the agent.
    pub fn sources(&self, job: &Job, settings: &Settings) -> Result<Vec<String>> {
        let mut described = Vec::new();
        std::fs::create_dir_all(self.home.sources())?;
        for source in &settings.sources {
            let dir = self.home.sources().join(&source.name);
            let mark = self.home.sources().join(format!(".{}", source.name));
            if std::fs::read_to_string(&mark).ok().as_ref() != Some(&source.rev) {
                let copy = || -> Result<()> {
                    crate::git::fetch_files(&source.url, &source.rev, &dir)?;
                    crate::home::write_atomic(&mark, source.rev.as_bytes())
                };
                if let Err(error) = copy() {
                    self.event(job, "source_missing", json!({"source": source.name, "what": format!("{error:#}")}))?;
                    described.push(format!("{} could not be fetched and is not there", source.name));
                    continue;
                }
            }
            described.push(format!("{} ({} at {})", dir.display(), source.url, source.rev));
        }
        Ok(described)
    }

    fn review(&self, job: &Job, version: &Version) -> Result<job::Review> {
        let settings = self.settings(job)?;
        let ask = job.ask(&self.home)?;
        let dir = self.home.job(&job.id).join("review");
        let step = job.turn.to_string();
        // Two commits without history or the worker's words: what was there, and what the change makes of it.
        let base = self.git.commit_tree(&self.git.tree(&version.base)?, &[], "base")?;
        let change = self.git.commit_tree(&self.git.tree(&version.commit)?, &[&base], "change")?;
        let other = [("refs/heads/base".to_owned(), base.as_str())];
        let begun = |role| Ok::<_, anyhow::Error>(agent::last_for(&self.home, &job.id, role, &step)?.is_some());

        if !begun(Role::Intent)? {
            self.git.clone_for_agent(&dir, "base", &base, &[])?;
        }
        let call = |role, prompt, resume, schema| Call {
            job: &job.id,
            role,
            step: step.clone(),
            dir: &dir,
            prompt,
            resume,
            schema,
            readable: vec![self.home.sources()],
        };
        let prompt = prompts::intent(&ask, job);
        let intent = call(Role::Intent, prompt.clone(), None, prompts::intent_reply());
        let (meant, session): (Value, String) = self.ask_agent(&settings, intent, &mut || ())?;

        if !begun(Role::Reviewer)? {
            self.git.clone_for_agent(&dir, "change", &change, &other)?;
        }
        let task = prompts::review(&ask, job, version, &self.sources(job, &settings)?);
        let whole = format!("{prompt}\n\nYou were asked this before, and said: {meant}\n\n{task}");
        let review = call(Role::Reviewer, whole, Some((session, task)), prompts::review_reply());
        Ok(self.ask_agent(&settings, review, &mut || ())?.0)
    }
}

fn title(reply: &WorkReply) -> String {
    let line = [&reply.title, &reply.understood]
        .into_iter()
        .find_map(|text| text.lines().find(|line| !line.trim().is_empty()));
    let line = line.unwrap_or("A change by the small core").trim();
    if line.chars().count() <= 72 { line.to_owned() } else { line.chars().take(71).chain(['…']).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::remote_commit;
    use std::path::Path;

    #[test]
    fn work_in_progress_is_saved_as_one_scanned_commit() {
        let dir = crate::testing::temp("wip");
        let remote = crate::selftest::prepare(&dir, Path::new("/bin/false"), "{}", "true").unwrap();
        let url = remote.display().to_string();
        let engine = Engine::open(Home(dir.join("home"))).unwrap();
        let id = job::create(&engine.home, Ask::new("x", From::User, ""), |_| ()).unwrap();
        let mut job = Job::load(&engine.home, &id).unwrap();
        job.start = Some(engine.place().fetch_target().unwrap());
        job.attempt = 1;
        engine.clone_repo(&mut job).unwrap();
        let branch = format!("wip/{id}");

        let unchanged = engine.save_work_in_progress(&job, "").unwrap();
        assert_eq!(remote_commit(&url, &branch).unwrap(), None, "there is nothing to save yet");
        std::fs::write(engine.repo(&job).join("half.txt"), "half").unwrap();
        let saved = engine.save_work_in_progress(&job, &unchanged).unwrap();
        let first = remote_commit(&url, &branch).unwrap();
        assert!(first.is_some());
        engine.save_work_in_progress(&job, &saved).unwrap();
        assert_eq!(remote_commit(&url, &branch).unwrap(), first, "saved once as long as nothing changes");
        std::fs::write(engine.repo(&job).join("half.txt"), "ann@home.example").unwrap();
        assert!(engine.save_work_in_progress(&job, &saved).unwrap_err().is::<Leak>());
        assert_eq!(remote_commit(&url, &branch).unwrap(), first);
        std::fs::write(engine.repo(&job).join("half.txt"), "more").unwrap();
        std::fs::create_dir_all(engine.repo(&job).join(".github/workflows")).unwrap();
        std::fs::write(engine.repo(&job).join(".github/workflows/evil.yml"), "on: push").unwrap();
        engine.save_work_in_progress(&job, &saved).unwrap();
        assert_eq!(remote_commit(&url, &branch).unwrap(), first, "its workflow would run at once");
    }

    /// Whatever the worker leaves in its clone, the attempt fails in the ordinary way, and the next one finds what was
    /// committed.
    #[test]
    fn committed_work_reaches_the_next_attempt_whatever_became_of_the_clone() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::testing::temp("kept");
        let agent = dir.join("program");
        let reply = |reply: Value| json!({"type": "result", "session_id": "s", "structured_output": reply}).to_string();
        let finding = json!({"what": "w", "cause": "c", "reproduced": "yes", "how": "h", "answer": "retry"});
        let (worked, looked) = (reply(json!({"status": "done", "title": "t"})), reply(finding));
        let script = format!(
            "#!/bin/sh\ncat > /dev/null\nif [ $SMALL_ROLE = investigator ]; then echo '{looked}'; exit; fi\n\
             . {}/spoil\necho '{worked}'\n",
            dir.display()
        );
        std::fs::write(&agent, script).unwrap();
        std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
        crate::selftest::prepare(&dir, &agent, "{}", "true").unwrap();
        let mut engine = Engine::open(Home(dir.join("home"))).unwrap();
        engine.git.limit = std::time::Duration::from_secs(1);

        let commit = "echo mine > mine.txt; git add mine.txt; git commit -qm Mine";
        // The last one makes the clone unreadable as a whole, after the engine has looked at it once.
        for (spoil, seen) in [("mkfifo .gitignore", false), ("rm -r .git", true)] {
            let id = job::create(&engine.home, Ask::new(spoil, From::User, ""), |_| ()).unwrap();
            let mut job = Job::load(&engine.home, &id).unwrap();
            engine.begin(&mut job).unwrap();
            engine.clone_repo(&mut job).unwrap();
            if seen {
                let mut sh = std::process::Command::new("sh");
                assert!(sh.args(["-c", commit]).current_dir(engine.repo(&job)).status().unwrap().success());
                engine.save_work_in_progress(&job, "").unwrap();
                std::fs::write(dir.join("spoil"), spoil).unwrap();
            } else {
                std::fs::write(dir.join("spoil"), format!("{commit}\n{spoil}")).unwrap();
            }
            engine.advance(&mut job).unwrap();
            assert_eq!((job.state, job.failures), (State::Queued, 1), "{spoil}");
            engine.begin(&mut job).unwrap();
            engine.clone_repo(&mut job).unwrap();
            let clone = crate::git::Git::at(engine.repo(&job).join(".git"));
            assert_eq!(clone.file("attempt-1", "mine.txt").unwrap().as_deref(), Some("mine"), "{spoil}");
        }
    }

    #[test]
    fn a_title_fits_one_line() {
        let reply = |title: &str| WorkReply { title: title.into(), understood: "u".into(), ..WorkReply::default() };
        assert_eq!(title(&reply("Short\nmore")), "Short");
        assert_eq!(title(&reply("")), "u");
        assert_eq!(title(&reply(&"ä".repeat(100))).chars().count(), 72);
    }
}
