//! Two programs firstmate's workers need, as this lab gives them: tmux, which is real, and treehouse, which is not.

use std::os::unix::net::UnixDatagram;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};

/// Set in scenes where firstmate must find no tmux: those that write their workers down by hand.
pub const NO_TMUX: &str = "LAB_NO_TMUX";

/// Becomes the real tmux. Where Unix sockets may not be opened, `loopback.rs` is loaded into it.
pub fn tmux(args: &[String]) -> Result<()> {
    if std::env::var_os(NO_TMUX).is_some() {
        bail!("error connecting to a terminal server: this scene has none (Operation not permitted)");
    }
    let program = std::env::current_exe()?;
    let real = real("tmux", &program).context("no tmux on this machine")?;
    let mut command = Command::new(real);
    if needs_loopback() {
        // `cargo build` puts the library beside the program; `cargo test` leaves it in `deps`.
        let places = ["libloopback.so", "deps/libloopback.so"].map(|name| program.with_file_name(name));
        let library = places.iter().find(|p| p.exists()).context("no libloopback.so: build the whole package")?;
        command.env("LD_PRELOAD", library);
    }
    Err(command.args(args).exec().into())
}

/// Does this place refuse Unix sockets?
pub fn needs_loopback() -> bool {
    UnixDatagram::unbound().is_err()
}

/// The first program of this name on the path that is not this one.
fn real(name: &str, this: &Path) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file() && p.canonicalize().ok().as_deref() != Some(this))
}

/// Names a file. `treehouse return` makes it and waits, so that a scene can kill a cleanup in the middle.
pub const RETURN_WAITS: &str = "LAB_RETURN_WAITS";

/// `treehouse get`: a worktree of the project in the current directory, and a shell in it. `treehouse return`: the
/// worktree is emptied and is free for the next one who asks. The real one does more, which no scene needs.
pub fn treehouse(args: &[&str]) -> Result<()> {
    match args {
        ["get", "--help"] => {
            println!("treehouse get [--lease]");
            return Ok(());
        }
        ["get"] => {}
        ["return", "--force", copy] => {
            if let Some(sign) = std::env::var_os(RETURN_WAITS) {
                std::fs::write(sign, "")?;
                sleep(Duration::from_secs(60));
            }
            git(copy, &["reset", "-q", "--hard"])?;
            git(copy, &["clean", "-q", "-ffd"])?;
            return Ok(std::fs::remove_file(in_use(Path::new(copy)))?);
        }
        _ => bail!("the lab's treehouse knows only `get` and `return --force`"),
    }
    let project = std::env::current_dir()?;
    let name = project.file_name().context("no project here")?;
    let pool = PathBuf::from(std::env::var("HOME")?).join("pool").join(project.to_string_lossy().replace('/', "-"));
    let copies = (1..).map(|n| pool.join(n.to_string()).join(name));
    let copy = copies.into_iter().find(|copy| !in_use(copy).exists()).context("no free slot")?;
    std::fs::create_dir_all(copy.parent().context("no slot")?)?;
    // Firstmate knows a pool by this file.
    std::fs::write(pool.join("treehouse-state.json"), "{}")?;
    std::fs::write(in_use(&copy), "")?;
    if copy.exists() {
        let head = Command::new("git").args(["rev-parse", "HEAD"]).output()?;
        git(&copy, &["checkout", "-q", "--detach", String::from_utf8_lossy(&head.stdout).trim()])?;
    } else {
        git(&project, &["worktree", "add", "-q", "--detach", &copy.to_string_lossy()])?;
    }
    Err(Command::new(std::env::var("SHELL")?).current_dir(copy).exec().into())
}

/// The sign, beside a worktree, that someone has it.
pub fn in_use(copy: &Path) -> PathBuf {
    copy.with_file_name("in-use")
}

fn git(dir: impl AsRef<Path>, words: &[&str]) -> Result<()> {
    ensure!(Command::new("git").current_dir(dir).args(words).status()?.success(), "git {words:?} failed");
    Ok(())
}
