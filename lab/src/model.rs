//! The scripted model: answers Claude Code's requests on a local port, with no judgment of its own.
//!
//! Everything around the model is real: Claude Code, its hooks, and firstmate's scripts. Only the decisions are
//! written down beforehand, so a run shows what code does and never what a model would choose.
//!
//! A message that says `RUN: <command>` makes it call the Bash tool with that command. Otherwise the first rule in
//! `rules.json` whose `when` is in the message decides.
//! `requests.jsonl` with the text the model was sent, which is the evidence of what reached the agent. Where a scene
//! makes the directory `bodies`, each request is also kept whole, under the number of its line.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use anyhow::{Context, Result};
use serde_json::{Value, json};

/// A rule that says this makes the request fail, as a provider's error would.
pub const BROKEN: &str = "the lab refuses this request";

static CALLS: AtomicUsize = AtomicUsize::new(0);
static LOG: Mutex<()> = Mutex::new(());

/// Listens on a free port, writes the address to `<dir>/address`, and serves until it is killed.
pub fn serve(dir: &Path) -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    fs::write(dir.join("address.new"), format!("http://{}", listener.local_addr()?))?;
    fs::rename(dir.join("address.new"), dir.join("address"))?;
    for stream in listener.incoming() {
        let (stream, dir) = (stream?, dir.to_path_buf());
        thread::spawn(move || {
            if let Err(error) = answer(stream, &dir) {
                eprintln!("lab model: {error:#}");
            }
        });
    }
    Ok(())
}

fn answer(stream: TcpStream, dir: &Path) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let (mut first, mut length) = (String::new(), 0);
    reader.read_line(&mut first)?;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line.trim().is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let path = first.split_whitespace().nth(1).unwrap_or("");
    if !path.starts_with("/v1/messages") || path.contains("count_tokens") {
        return send(stream, "application/json", r#"{"input_tokens":1000}"#);
    }
    let request: Value = serde_json::from_slice(&body).context("a request that is not JSON")?;
    let said = last_words(&request);
    let (text, tool) = decide(&request, &said, dir);
    if text == BROKEN {
        log(&request, &said, &text, None, dir)?;
        return refuse(stream);
    }
    log(&request, &said, &text, tool.as_deref(), dir)?;
    let message = message(&request, &text, tool.as_deref());
    if request["stream"] == true {
        send(stream, "text/event-stream", &events(&message))
    } else {
        send(stream, "application/json", &message.to_string())
    }
}

fn send(mut stream: TcpStream, kind: &str, body: &str) -> Result<()> {
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
    )?;
    Ok(())
}

fn refuse(mut stream: TcpStream) -> Result<()> {
    let body = json!({"type": "error", "error": {"type": "invalid_request_error", "message": BROKEN}}).to_string();
    let length = body.len();
    write!(
        stream,
        "HTTP/1.1 400 Bad Request\r\ncontent-type: application/json\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{body}"
    )?;
    Ok(())
}

/// The text of everything the user's side sent since the model last spoke.
fn last_words(request: &Value) -> String {
    let messages = request["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    let since = messages.iter().rposition(|m| m["role"] == "assistant").map_or(0, |at| at + 1);
    messages[since..].iter().map(|m| words(&m["content"])).collect::<Vec<_>>().join("\n")
}

fn words(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .map(|p| {
                if p["type"] == "tool_result" {
                    format!("[tool result] {}", words(&p["content"]))
                } else {
                    words(&p["text"])
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// What to say, and the command to run if there is one.
fn decide(request: &Value, said: &str, dir: &Path) -> (String, Option<String>) {
    let can_run = request["tools"].as_array().is_some_and(|tools| tools.iter().any(|t| t["name"] == "Bash"));
    if said.contains("[tool result]") {
        return ("Done.".into(), None);
    }
    if can_run && let Some(command) = said.rsplit_once("RUN: ").and_then(|(_, rest)| rest.lines().next()) {
        return ("Running it.".into(), Some(command.to_owned()));
    }
    let rules = fs::read(dir.join("rules.json")).ok().and_then(|r| serde_json::from_slice::<Value>(&r).ok());
    for rule in rules.as_ref().and_then(Value::as_array).into_iter().flatten() {
        if rule["when"].as_str().is_some_and(|when| said.contains(when)) {
            let run = rule["run"].as_str().filter(|_| can_run).map(str::to_owned);
            return (rule["say"].as_str().unwrap_or("Noted.").to_owned(), run);
        }
    }
    ("Noted.".into(), None)
}

fn log(request: &Value, said: &str, text: &str, run: Option<&str>, dir: &Path) -> Result<()> {
    let user: Value = serde_json::from_str(request["metadata"]["user_id"].as_str().unwrap_or("")).unwrap_or_default();
    let line = json!({
        "at": jiff::Timestamp::now().to_string(), "session": user["session_id"], "model": request["model"],
        "tools": request["tools"].as_array().into_iter().flatten().map(|t| &t["name"]).collect::<Vec<_>>(),
        "said": said, "reply": text, "run": run, "marks": marks(&request.to_string()),
    });
    let _one_at_a_time = LOG.lock().unwrap();
    let path: PathBuf = dir.join("requests.jsonl");
    let number = fs::read_to_string(&path).map_or(0, |all| all.lines().count());
    let bodies = dir.join("bodies");
    if bodies.is_dir() {
        fs::write(bodies.join(format!("{number}.json")), request.to_string())?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(format!("{line}\n").as_bytes())?;
    Ok(())
}

/// The lab puts marks in files the model is sent. Which ones does this request hold, anywhere in it?
fn marks(body: &str) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    for (at, _) in body.match_indices("LAB-MARK-") {
        let mark: String = body[at..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
        if !found.contains(&mark) {
            found.push(mark);
        }
    }
    found
}

fn message(request: &Value, text: &str, run: Option<&str>) -> Value {
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    let mut content = vec![json!({"type": "text", "text": text})];
    if let Some(command) = run {
        let input = json!({"command": command, "description": "Run the scripted command"});
        content.push(json!({"type": "tool_use", "id": format!("toolu_lab{call:06}"), "name": "Bash", "input": input}));
    }
    json!({
        "id": format!("msg_lab{call:06}"), "type": "message", "role": "assistant", "model": request["model"],
        "content": content, "stop_reason": if run.is_some() { "tool_use" } else { "end_turn" }, "stop_sequence": null,
        "usage": {"input_tokens": 1000, "output_tokens": 10},
    })
}

/// The same message as the stream of events Claude Code reads.
fn events(message: &Value) -> String {
    let mut out = String::new();
    let mut event =
        |value: Value| out += &format!("event: {}\ndata: {value}\n\n", value["type"].as_str().unwrap_or(""));
    let mut start = message.clone();
    start["content"] = json!([]);
    start["stop_reason"] = Value::Null;
    event(json!({"type": "message_start", "message": start}));
    for (index, block) in message["content"].as_array().into_iter().flatten().enumerate() {
        let (mut empty, delta) = (
            block.clone(),
            if block["type"] == "text" {
                json!({"type": "text_delta", "text": block["text"]})
            } else {
                json!({"type": "input_json_delta", "partial_json": block["input"].to_string()})
            },
        );
        if block["type"] == "text" {
            empty["text"] = json!("")
        } else {
            empty["input"] = json!({})
        }
        event(json!({"type": "content_block_start", "index": index, "content_block": empty}));
        event(json!({"type": "content_block_delta", "index": index, "delta": delta}));
        event(json!({"type": "content_block_stop", "index": index}));
    }
    let end = json!({"stop_reason": message["stop_reason"], "stop_sequence": null});
    event(json!({"type": "message_delta", "delta": end, "usage": {"output_tokens": 10}}));
    event(json!({"type": "message_stop"}));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(text: &str, tool: &str) -> Value {
        json!({"tools": [{"name": tool}], "messages": [{"role": "user", "content": "RUN: old"},
            {"role": "assistant", "content": "Done."}, {"role": "user", "content": [{"type": "text", "text": text}]}]})
    }

    fn decided(text: &str, tool: &str) -> (String, Option<String>) {
        let request = request(text, tool);
        decide(&request, &last_words(&request), Path::new("/nonexistent"))
    }

    #[test]
    fn only_the_newest_words_are_obeyed_and_only_with_a_shell() {
        assert_eq!(decided("RUN: true\nmore", "Bash").1.as_deref(), Some("true"));
        assert_eq!(decided("RUN: true", "Read").1, None);
        assert_eq!(decided("hello", "Bash"), ("Noted.".into(), None));
    }
}
