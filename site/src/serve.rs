//! Shows the site in a browser, from memory.

use std::net::{IpAddr, UdpSocket};

use anyhow::{Result, anyhow};
use tiny_http::{Header, Response, Server};

use crate::Files;

const PORT: u16 = 8000;

/// Serves the files until the program is stopped. Only this machine can reach them, unless `phone` is set.
pub fn serve(files: &Files, phone: bool) -> Result<()> {
    let host = if phone { "0.0.0.0" } else { "127.0.0.1" };
    // Another program may have the usual port. Then any free one will do.
    let server = Server::http((host, PORT))
        .or_else(|_| Server::http((host, 0)))
        .map_err(|e| anyhow!("{e}"))?;
    let port = server.server_addr().to_ip().map_or(PORT, |a| a.port());
    let here = format!("http://127.0.0.1:{port}/");
    println!("The site is at {here}");
    if phone {
        match address_on_network() {
            Some(ip) => println!("On a phone in the same network: http://{ip}:{port}/"),
            None => println!("This machine seems to be in no network, so a phone cannot reach it."),
        }
    }
    println!("Ctrl-C stops it.");
    // Without a browser the address above is all there is.
    let _ = open::that_detached(&here);
    for request in server.incoming_requests() {
        let (status, kind, body) = answer(files, request.url());
        let header = Header::from_bytes("Content-Type", kind)
            .map_err(|()| anyhow!("a header with {kind}"))?;
        // A reader who has gone away is no reason to stop.
        let _ = request.respond(
            Response::from_string(body)
                .with_status_code(status)
                .with_header(header),
        );
    }
    Ok(())
}

fn answer<'a>(files: &'a Files, url: &str) -> (u16, &'static str, &'a str) {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches('/');
    let path = if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else {
        path.to_owned()
    };
    let kind = if path.ends_with(".css") {
        "text/css; charset=utf-8"
    } else {
        "text/html; charset=utf-8"
    };
    match files.get(&path) {
        Some(text) => (200, kind, text),
        None => (404, "text/plain; charset=utf-8", "There is no such page."),
    }
}

/// The address by which others in the network reach this machine. Connecting a UDP socket sends nothing. It only makes
/// the system choose the address it would send from.
fn address_on_network() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    socket.local_addr().ok().map(|a| a.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_finds_its_file_and_nothing_else() {
        let files = Files::from([
            ("index.html".into(), "home".into()),
            ("a/index.html".into(), "a".into()),
        ]);
        assert_eq!(answer(&files, "/").2, "home");
        assert_eq!(answer(&files, "/index.html?x=1").2, "home");
        assert_eq!(answer(&files, "/a/").2, "a");
        assert_eq!(answer(&files, "/../Cargo.toml").0, 404);
    }
}
