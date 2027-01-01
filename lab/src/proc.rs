//! Process numbers as the processes themselves know them.
//!
//! In a nested sandbox `/proc` can belong to an outer process namespace: the numbers it shows are not the numbers
//! `$$` and `kill` use. Firstmate compares the two all the time. This stand-in for `ps`
//! reads `/proc` and translates every number into the reader's own namespace. Where the numbers already agree they
//! change nothing, so the lab always uses them.

use std::collections::HashMap;
use std::fs;
use std::process::exit;

pub struct Process {
    pub pid: i64,
    pub ppid: i64,
    pgid: i64,
    tpgid: i64,
    pub tty: String,
    pub state: String,
    pub comm: String,
    pub args: String,
    started: i64,
    uid: String,
    outer: i64,
}

/// Every process of this namespace, oldest first.
pub fn processes() -> Vec<Process> {
    let depth = ids(&fs::read_to_string("/proc/self/status").unwrap_or_default(), "NSpid").len();
    let boot: i64 = fs::read_to_string("/proc/stat")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("btime ")?.trim().parse().ok())
        .unwrap_or(0);
    let mut seen = vec![];
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(outer) = entry.file_name().to_string_lossy().parse::<i64>() else { continue };
        if let Some(process) = read(outer, depth, boot) {
            seen.push(process);
        }
    }
    let inner: HashMap<i64, i64> = seen.iter().map(|p| (p.outer, p.pid)).collect();
    for p in &mut seen {
        p.ppid = inner.get(&p.ppid).copied().unwrap_or(0);
        p.tpgid = inner.get(&p.tpgid).copied().unwrap_or(-1);
    }
    seen.sort_by_key(|p| p.pid);
    seen
}

fn ids(status: &str, key: &str) -> Vec<i64> {
    let line = status.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'));
    line.unwrap_or("").split_whitespace().filter_map(|n| n.parse().ok()).collect()
}

fn read(outer: i64, depth: usize, boot: i64) -> Option<Process> {
    let file = |name: &str| fs::read(format!("/proc/{outer}/{name}")).ok();
    let status = String::from_utf8_lossy(&file("status")?).into_owned();
    let at = |key| ids(&status, key).get(depth - 1).copied();
    let stat = String::from_utf8_lossy(&file("stat")?).into_owned();
    let (head, tail) = stat.rsplit_once(") ")?;
    let comm = head.split_once('(')?.1.to_owned();
    let fields: Vec<&str> = tail.split_whitespace().collect();
    let number = |i: usize| fields.get(i).and_then(|f| f.parse::<i64>().ok()).unwrap_or(0);
    let device = number(4);
    let raw = file("cmdline").unwrap_or_default();
    let args = String::from_utf8_lossy(&raw).trim_end_matches('\0').replace(['\0', '\n'], " ");
    Some(Process {
        pid: at("NSpid")?,
        ppid: number(1),
        pgid: at("NSpgid").unwrap_or(0),
        tpgid: number(5),
        tty: if (device >> 8) & 0xfff == 136 { format!("pts/{}", device & 0xff) } else { "?".into() },
        state: fields.first()?.to_string(),
        args: if args.is_empty() { format!("[{comm}]") } else { args },
        comm,
        started: boot + number(19) / 100,
        uid: ids(&status, "Uid").first()?.to_string(),
        outer,
    })
}

impl Process {
    fn field(&self, name: &str) -> String {
        match name {
            "pid" => self.pid.to_string(),
            "ppid" => self.ppid.to_string(),
            "pgid" | "pgrp" => self.pgid.to_string(),
            "tpgid" => self.tpgid.to_string(),
            "tty" | "tt" => self.tty.clone(),
            "stat" | "state" | "s" => self.state.clone(),
            "comm" | "ucomm" => self.comm.clone(),
            "args" | "command" | "cmd" => self.args.clone(),
            "lstart" => {
                let time = jiff::Timestamp::from_second(self.started).unwrap_or_default();
                time.to_zoned(jiff::tz::TimeZone::UTC).strftime("%a %b %e %H:%M:%S %Y").to_string()
            }
            other => {
                eprintln!("lab ps: no field {other}");
                exit(2)
            }
        }
    }
}

/// The options firstmate uses: `-p`, `-t`, `-u`, `-e`/`-A`/`-ax`, and `-o` once or more.
pub fn ps(args: &[String]) -> ! {
    let (mut fields, mut titled) = (Vec::<String>::new(), false);
    let (mut pids, mut tty, mut uid, mut all) = (None::<Vec<i64>>, None, None, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let Some(letters) = arg.strip_prefix('-') else {
            eprintln!("lab ps: unknown argument {arg}");
            exit(2)
        };
        for letter in letters.chars() {
            match letter {
                'e' | 'A' | 'a' | 'x' => all = true,
                'w' | 'E' => {}
                'o' => {
                    for field in rest.next().map(String::as_str).unwrap_or("").split(',') {
                        titled |= !field.ends_with('=');
                        fields.push(field.trim_end_matches('=').to_owned());
                    }
                }
                'p' => {
                    let list = rest.next().map(String::as_str).unwrap_or("");
                    pids = Some(list.split([',', ' ']).filter_map(|p| p.parse().ok()).collect());
                }
                't' => tty = rest.next().cloned(),
                'u' => uid = rest.next().cloned(),
                _ => {
                    eprintln!("lab ps: unknown option {arg}");
                    exit(2)
                }
            }
        }
    }
    if titled {
        println!("{}", fields.join(" ").to_uppercase());
    }
    let mut found = false;
    for p in processes() {
        let wanted = match (&pids, &tty, &uid) {
            (Some(pids), _, _) => pids.contains(&p.pid),
            (_, Some(tty), _) => p.tty == *tty,
            (_, _, Some(uid)) => p.uid == *uid || uid == "root" && p.uid == "0",
            _ => all,
        };
        if wanted {
            found = true;
            println!("{}", fields.iter().map(|f| p.field(f)).collect::<Vec<_>>().join(" "));
        }
    }
    exit(i32::from(!found))
}

/// The two questions firstmate's cleanup asks of `lsof`: in which directory each process is, and who has a file open.
pub fn lsof(args: &[&str]) -> ! {
    match args {
        ["-a", "-d", "cwd", "-Fpn"] => {
            for p in processes() {
                if let Ok(dir) = fs::read_link(format!("/proc/{}/cwd", p.outer)) {
                    println!("p{}\nfcwd\nn{}", p.pid, dir.display());
                }
            }
            exit(0)
        }
        // No scene leaves a process that holds a git lock file.
        ["--", _] => exit(1),
        _ => {
            eprintln!("lab lsof: unknown question {args:?}");
            exit(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_is_listed_under_the_number_it_knows_itself_by() {
        let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        let all = processes();
        let found = all.iter().find(|p| p.pid == i64::from(child.id()));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(found.expect("the child is listed").ppid, i64::from(std::process::id()));
    }
}
