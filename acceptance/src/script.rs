//! What the scripted agent does. A test writes a list of [`Turn`]s; every time the engine starts the agent, the first
//! turn that fits is used up (turns that last forever come after all others), and the agent leaves a [`Call`] saying how it was started.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Files beside the agent's program.
pub const SCRIPT: &str = "script.json";
pub const CALLS: &str = "calls";

/// What the agent does in one call.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Turn {
    /// Set when the turn is added to a script.
    pub id: usize,
    pub role: String,
    /// Only for a session whose prompts contain this text.
    pub when: Option<String>,
    /// Use this turn every time it fits, not once.
    pub forever: bool,
    pub steps: Vec<Step>,
    pub end: End,
    pub reply: Value,
    pub cost: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Write { path: String, text: String },
    Commit(String),
    Sh(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// Stream a result holding the reply.
    Reply,
    /// Say nothing more and never exit.
    Hang,
    /// Exit with an error and no result.
    Vanish,
    /// Behave as if the session to resume no longer exists.
    LostSession,
}

impl Turn {
    fn new(role: &str, cost: f64, reply: Value) -> Self {
        Self {
            id: 0,
            role: role.into(),
            when: None,
            forever: false,
            steps: vec![],
            end: End::Reply,
            reply,
            cost,
        }
    }

    /// A worker that is done. Without steps it has changed nothing.
    pub fn worker() -> Self {
        Self::new(
            "worker",
            0.10,
            json!({"status": "done", "understood": "the request as asked", "how_to_tell": "look at the file",
                "summary": "made the change", "title": "Make the change", "unsure": "", "question": "",
                "next": [], "lesson": ""}),
        )
    }

    pub fn intent() -> Self {
        Self::new(
            "intent",
            0.02,
            json!({"meant": "the plain reading", "expects": ["the change is there"]}),
        )
    }

    /// A reviewer that is content.
    pub fn reviewer() -> Self {
        Self::new(
            "reviewer",
            0.03,
            json!({"verdict": "pass", "is_what_they_meant": true, "evidence": "ran it", "problems": [],
                "notes": [], "could_not_check": ""}),
        )
    }

    pub fn reviewer_finds(problem: &str) -> Self {
        Self::reviewer()
            .set("verdict", "fail")
            .set("problems", json!([{"what": problem, "evidence": "ran it"}]))
    }

    /// An investigator with one of the five answers.
    pub fn investigator(answer: &str) -> Self {
        Self::new(
            "investigator",
            0.04,
            json!({"what": "it stopped", "cause": "not known", "reproduced": "not tried", "how": "", "answer": answer,
                "request": "", "case": "", "expect": "it finishes", "undo": "", "guidance": "", "lesson": ""}),
        )
    }

    /// The design does not name the field the notebook comes back in, so the agent puts `text` in every string field
    /// the schema asks for.
    pub fn notebook(text: &str) -> Self {
        Self::new("notebook", 0.01, json!({"*": text}))
    }

    pub fn set(mut self, field: &str, value: impl Into<Value>) -> Self {
        self.reply[field] = value.into();
        self
    }

    pub fn stuck(self) -> Self {
        self.set("status", "stuck")
            .set("summary", "could not do it")
    }

    pub fn write(mut self, path: &str, text: &str) -> Self {
        self.steps.push(Step::Write {
            path: path.into(),
            text: text.into(),
        });
        self
    }

    pub fn commit(mut self, message: &str) -> Self {
        self.steps.push(Step::Commit(message.into()));
        self
    }

    /// Runs a shell command in the agent's working directory; the turn breaks loudly if it fails.
    pub fn sh(mut self, command: &str) -> Self {
        self.steps.push(Step::Sh(command.into()));
        self
    }

    pub fn when(mut self, text: &str) -> Self {
        self.when = Some(text.into());
        self
    }

    pub fn forever(mut self) -> Self {
        self.forever = true;
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = usd;
        self
    }

    pub fn end(mut self, end: End) -> Self {
        self.end = end;
        self
    }
}

/// How the agent was started, in what state it found its clone, and what it did. Written before its first step.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Call {
    pub number: usize,
    pub role: String,
    pub pid: u32,
    /// The id of the turn used, or none for the default behaviour of the role.
    pub turn: Option<usize>,
    pub session: String,
    pub cost: f64,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: String,
    pub prompt: String,
    pub system_prompt: String,
    pub settings: Value,
    /// Every file in the working directory, apart from `.git`.
    pub files: Vec<String>,
    /// Every commit reachable from any ref in the working directory: names and whole messages.
    pub history: String,
    /// Earlier calls whose process is still alive.
    pub still_running: Vec<usize>,
    /// The steps are finished; what is left is the ending.
    pub steps_done: bool,
}

impl Call {
    /// The value after a flag, as in `--model x` or `--model=x`.
    pub fn flag(&self, name: &str) -> Option<&str> {
        let position = self.args.iter().position(|arg| arg == name);
        let joined = || {
            self.args
                .iter()
                .find_map(|arg| arg.strip_prefix(name)?.strip_prefix('='))
        };
        position
            .and_then(|at| self.args.get(at + 1))
            .map(String::as_str)
            .or_else(joined)
    }

    pub fn resumed(&self) -> Option<&str> {
        self.flag("--resume")
    }

    /// Everything the agent could read without opening a file: where a leak to it would show.
    pub fn everything_it_was_told(&self) -> String {
        format!(
            "{:?}\n{:?}\n{}\n{}\n{}\n{}\n{:?}\n{}",
            self.args,
            self.env,
            self.cwd,
            self.prompt,
            self.system_prompt,
            self.settings,
            self.files,
            self.history
        )
    }
}
