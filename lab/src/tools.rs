//! Two programs firstmate's workers need, as this lab gives them: tmux, which is real, and treehouse, which is not.

use std::os::unix::net::UnixDatagram;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// `treehouse get`: a new worktree of the project in the current directory, and a shell in it. The real one also keeps
/// a pool and hands worktrees on, which no scene needs.
pub fn treehouse(args: &[&str]) -> Result<()> {
    match args {
        ["get", "--help"] => {
            println!("treehouse get [--lease]");
            return Ok(());
        }
        ["get"] => {}
        _ => bail!("the lab's treehouse knows only `get`"),
    }
    let project = std::env::current_dir()?;
    let name = project.file_name().context("no project here")?;
    let pool = PathBuf::from(std::env::var("HOME")?).join("pool");
    let slot = (1..).map(|n| pool.join(n.to_string())).find(|slot| !slot.exists()).context("no free slot")?;
    let copy = slot.join(name);
    std::fs::create_dir_all(&slot)?;
    let made = Command::new("git").args(["worktree", "add", "-q", "--detach"]).arg(&copy).status()?;
    ensure!(made.success(), "no worktree");
    Err(Command::new(std::env::var("SHELL")?).current_dir(copy).exec().into())
}
