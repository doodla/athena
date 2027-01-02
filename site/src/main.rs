//! `cargo run -p site` makes the site and opens it. See README.md for the other ways to call it.

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

const USAGE: &str =
    "usage: site                   make the site, serve it on this machine and open it
       site --phone           the same, and also let other devices on this network open it
       site build <directory> write the site as files";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let make = || site::build(&here.join("../studies"), &here.join("content/journey.json"));
    match args.as_slice() {
        [] => site::serve::serve(&make()?, false),
        ["--phone"] => site::serve::serve(&make()?, true),
        ["build", to] => {
            let files = make()?;
            site::write(&files, &PathBuf::from(to))?;
            println!("{} files in {to}", files.len());
            Ok(())
        }
        ["--help" | "-h"] => {
            println!("{USAGE}");
            Ok(())
        }
        _ => bail!("{USAGE}"),
    }
}
