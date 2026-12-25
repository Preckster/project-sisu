// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The answers without end of the smoke test's checks of issue #795, and what the server saw of
//! their connections. Every address is under `/unending/`, and `?name=` names what is asked about.

use std::collections::BTreeMap;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::{Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// How long a question waits for what it asks about.
const PATIENCE: Duration = Duration::from_secs(5);

/// How long an answer goes on if the engine never closes its connection.
const LONGEST_ANSWER: Duration = Duration::from_secs(15);

/// What has happened, by name: `true` is what the check wants.
static SEEN: (Mutex<BTreeMap<String, bool>>, Condvar) =
    (Mutex::new(BTreeMap::new()), Condvar::new());

/// The first value of a name stays: a later request of the same name says nothing.
fn note(name: &str, value: bool) {
    if let Ok(mut seen) = SEEN.0.lock() {
        seen.entry(name.to_owned()).or_insert(value);
    }
    SEEN.1.notify_all();
}

/// What was noted for `name`, waiting for it if there is nothing yet.
fn wait_for(name: &str) -> Option<bool> {
    let seen = SEEN.0.lock().ok()?;
    let (seen, _) = SEEN
        .1
        .wait_timeout_while(seen, PATIENCE, |seen| !seen.contains_key(name))
        .ok()?;
    seen.get(name).copied()
}

/// Whether the other end has closed the connection. Waits a moment if it has not.
fn is_closed(stream: &mut TcpStream) -> bool {
    match stream.read(&mut [0; 64]) {
        Ok(read) => read == 0,
        Err(error) => !matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
    }
}

/// An answer that begins with `first` and has no end. `chunk` is what is sent now and then
/// after that, which may be nothing. Notes under `name` that the connection was closed, or that
/// it was not.
fn without_end(
    stream: &mut TcpStream,
    name: &str,
    content_type: &str,
    headers: &str,
    first: &[u8],
    chunk: &[u8],
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_millis(50)))?;
    let mut send = || -> std::io::Result<bool> {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nCache-Control: no-store\r\n\
             {headers}Connection: close\r\n\r\n"
        )?;
        stream.write_all(first)?;
        let deadline = Instant::now() + LONGEST_ANSWER;
        while Instant::now() < deadline {
            if is_closed(stream) {
                return Ok(true);
            }
            stream.write_all(chunk)?;
        }
        Ok(false)
    };
    // A write that fails says that the connection is closed too.
    let closed = send().unwrap_or(true);
    note(&format!("closed-{name}"), closed);
    Ok(())
}

/// A page's first bytes, more than the engine reads before it makes the document.
fn page(markup: &str) -> Vec<u8> {
    format!("<!DOCTYPE html>{markup}<!--{}-->", " ".repeat(2000)).into_bytes()
}

/// A WAV file that says it is very long, up to its first samples.
fn sound() -> Vec<u8> {
    let size: u32 = 0x7fff_0000;
    let mut wav = b"RIFF".to_vec();
    wav.extend_from_slice(&(size + 36).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    for (value, bytes) in [
        (16, 4),
        (1, 2),
        (1, 2),
        (8000, 4),
        (8000, 4),
        (1, 2),
        (8, 2),
    ] {
        wav.extend_from_slice(&u32::to_le_bytes(value)[..bytes]);
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&size.to_le_bytes());
    wav.resize(wav.len() + 4096, 0x80);
    wav
}

/// Answers a request for an address under `/unending/`. `png` is a picture of one pixel.
pub(crate) fn answer(stream: &mut TcpStream, target: &str, png: &[u8]) -> std::io::Result<()> {
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let name = query.strip_prefix("name=").unwrap_or_default();
    let what = path.strip_prefix("/unending/").unwrap_or_default();
    // Says that the request has arrived, for `started`.
    note(&format!("started-{what}"), true);
    let small = |stream: &mut TcpStream, body: &str| {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    };
    let said = |value: Option<bool>| value.map_or("none".to_owned(), |value| value.to_string());
    let html = "text/html; charset=utf-8";
    match what {
        "mark" => {
            note(&format!("started-{name}"), true);
            small(stream, "")
        },
        "started" => small(stream, &said(wait_for(&format!("started-{name}")))),
        "closed" => small(stream, &said(wait_for(&format!("closed-{name}")))),
        "removed" | "tab" => without_end(stream, what, html, "", &page(""), b"<i></i>"),
        "quiet" => without_end(stream, what, html, "", &page(""), b""),
        "stopped" => without_end(
            stream,
            what,
            html,
            "",
            &page("<script>setTimeout(() => window.stop(), 300)</script>"),
            b"",
        ),
        "refused" => without_end(
            stream,
            what,
            html,
            "X-Frame-Options: DENY\r\n",
            &page(""),
            b"",
        ),
        // The headers come after the frame is gone, so there is never a document.
        "late" => {
            thread::sleep(Duration::from_millis(1500));
            without_end(stream, what, html, "", &page(""), b"<i></i>")
        },
        "media-document" | "sound" => {
            without_end(stream, what, "audio/wav", "", &sound(), &[0x80; 400])
        },
        // A request that goes on after its page has gone: was it still wanted when the answer
        // came, two seconds later?
        "keepalive" => {
            stream.set_read_timeout(Some(Duration::from_secs(2)))?;
            note("kept", !is_closed(stream));
            small(stream, "")
        },
        "kept" => small(stream, &said(wait_for("kept"))),
        // A picture that arrives in two parts, and may be stored. The first is enough for the
        // engine to make the document.
        "slow.png" => {
            let mut body = png.to_vec();
            body.resize(4000, 0);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nCache-Control: max-age=60\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )?;
            stream.write_all(&body[..2000])?;
            stream.flush()?;
            thread::sleep(Duration::from_millis(1000));
            stream.write_all(&body[2000..])
        },
        _ => small(stream, "no such answer"),
    }
}
