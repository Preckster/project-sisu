// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The page test of a lost content process (issue #934): with the pages in content processes, the
//! process of one tab is ended from outside. The engine tells the window that the tab crashed and
//! shows the page for a crashed tab in it, the other tab goes on, and "reload" brings the page
//! back in a new process. It needs no display. The content processes are `preck-shell`, so that
//! its `--content-process` is what is tested.
//!
//! The engine starts once in a process, so what is done with it here is one test. The other starts
//! `preck-shell --multiprocess` and sees that it starts a content process.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use preck_shell::engine::{Engine, run_pages_in_content_processes};
use url::Url;

fn serve(listener: TcpListener) {
    for stream in listener.incoming().flatten() {
        thread::spawn(move || answer(stream));
    }
}

fn answer(mut stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let path = request_line.split_whitespace().nth(1).unwrap_or("/");
    let title = path.trim_start_matches('/').to_owned();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
    }
    let body = format!("<!doctype html><title>{title}</title><p>page {title}</p>");
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nCache-Control: no-store\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// The content processes that the process `parent_id` has started and that have not ended.
#[cfg(target_os = "linux")]
fn content_processes(parent_id: u32) -> Vec<u32> {
    let own = parent_id.to_string();
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").expect("/proc").flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        // "pid (name) state parent ...": the name can hold anything, so read after it.
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let parent = stat
            .rsplit_once(')')
            .and_then(|(_, rest)| rest.split_whitespace().nth(1));
        let line = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        if parent == Some(&own) &&
            line.split(|byte| *byte == 0)
                .any(|argument| argument == b"--content-process")
        {
            found.push(pid);
        }
    }
    found
}

#[cfg(target_os = "windows")]
fn content_processes(parent_id: u32) -> Vec<u32> {
    // PowerShell is a child of the test's process, and its command line holds the word that is
    // looked for. Only `preck-shell` is counted, so neither it nor the PowerShell of the other
    // test, which runs at the same time, is.
    let question = format!(
        "Get-CimInstance Win32_Process -Filter 'ParentProcessId={parent_id}' | \
         Where-Object {{ $_.Name -eq 'preck-shell.exe' -and $_.CommandLine -like '*--content-process*' }} | \
         ForEach-Object {{ $_.ProcessId }}"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &question])
        .output()
        .expect("PowerShell");
    assert!(output.status.success(), "{output:?}");
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .filter_map(|pid| pid.parse().ok())
        .collect()
}

/// Ends a process. Returns whether it was still there to be ended.
fn end(pid: u32) -> bool {
    let pid = pid.to_string();
    let status = if cfg!(target_os = "windows") {
        Command::new("taskkill").args(["/F", "/PID", &pid]).status()
    } else {
        Command::new("kill").args(["-KILL", &pid]).status()
    };
    status.expect("a program that ends a process").success()
}

fn until(engine: &Engine, what: &str, done: impl Fn(&Engine) -> bool) {
    let started = Instant::now();
    while !done(engine) {
        assert!(
            started.elapsed() < Duration::from_secs(90),
            "{what}: {:?}",
            (0..engine.tab_count())
                .map(|index| engine.page_of(index))
                .collect::<Vec<_>>()
        );
        engine.spin();
        thread::sleep(Duration::from_millis(10));
    }
}

fn loaded(engine: &Engine, index: usize, title: &str) -> bool {
    engine
        .page_of(index)
        .is_some_and(|page| page.loaded && page.title.as_deref() == Some(title))
}

/// What the text of the page that is shown is.
fn text(engine: &Engine) -> String {
    engine.read("document.body.textContent");
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) {
        engine.spin();
        if let Some(text) = engine.take_read().into_iter().next() {
            return text;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the page did not answer");
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
#[test]
fn a_tab_whose_content_process_ends_shows_that_it_crashed_and_the_other_goes_on() {
    run_pages_in_content_processes(Some(env!("CARGO_BIN_EXE_preck-shell").into()));

    let listener = TcpListener::bind("127.0.0.1:0").expect("a port on the loopback address");
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || serve(listener));
    let address = |title: &str| Url::parse(&format!("http://127.0.0.1:{port}/{title}")).unwrap();

    let mut engine = Engine::new(|| {}, PhysicalSize::new(800, 600), 1.0, address("first"))
        .expect("the engine starts");
    until(&engine, "the first page", |engine| {
        loaded(engine, 0, "first")
    });
    let own = std::process::id();
    let of_first = content_processes(own);
    assert_eq!(of_first.len(), 1, "the page runs in a process of its own");

    engine.open_tab(address("second"));
    until(&engine, "the second page", |engine| {
        loaded(engine, 1, "second")
    });
    assert_eq!(content_processes(own).len(), 2, "one process for each tab");

    assert!(end(of_first[0]));
    until(&engine, "the first tab is told of the crash", |engine| {
        engine.page_of(0).is_some_and(|page| page.crashed.is_some())
    });
    let shown = |engine: &Engine| {
        let text = text(engine);
        text.contains("content process of this page")
    };
    until(&engine, "the page for a crashed tab", shown);

    engine.select_tab(1);
    let other = engine.page();
    assert!(other.crashed.is_none(), "{other:?}");
    assert_eq!(text(&engine), "page second");
    engine.load(address("third"));
    until(&engine, "the other tab loads another page", |engine| {
        loaded(engine, 1, "third")
    });

    engine.select_tab(0);
    engine.reload();
    until(&engine, "the first page is back", |engine| {
        loaded(engine, 0, "first") && text(engine) == "page first"
    });
    assert!(engine.page().crashed.is_none(), "{:?}", engine.page());

    // Asking for another address leaves the crash too.
    for pid in content_processes(own) {
        assert!(end(pid));
    }
    until(&engine, "the tab is told of the second crash", |engine| {
        engine.page().crashed.is_some()
    });
    until(&engine, "the page for a crashed tab again", shown);
    engine.load(address("fourth"));
    assert!(engine.page().crashed.is_none(), "{:?}", engine.page());
    until(&engine, "another page after a crash", |engine| {
        loaded(engine, 0, "fourth")
    });

    // Issue #1155: what is asked for right after the crash, before the page for a crashed tab
    // is there, is done too.
    // Only the process of the page shown may be ended. The loss of any other that holds a page
    // of the tab, one in the history or one on its way out, is reported for the tab a second
    // time, perhaps after the next address has been asked for. So a new tab takes over, which
    // has no page for a crashed tab in its history, and each time the processes that pages
    // have left are waited for.
    let alone = engine.open_tab(address("alone"));
    engine.select_tab(alone);
    until(&engine, "a tab of its own", |engine| {
        loaded(engine, alone, "alone")
    });
    assert!(engine.close_tab(1, 0));
    assert!(engine.close_tab(0, 0));
    let crash = |engine: &Engine| {
        until(engine, "one content process", |_| {
            content_processes(own).len() == 1
        });
        for pid in content_processes(own) {
            assert!(end(pid));
        }
        until(engine, "the tab is told of a crash", |engine| {
            engine.page().crashed.is_some()
        });
    };
    let show = |engine: &Engine, title: &str| {
        until(engine, title, |engine| {
            loaded(engine, 0, title) && text(engine) == format!("page {title}")
        });
    };
    for round in 0..50 {
        let title = format!("address{round}");
        crash(&engine);
        engine.load(address(&title));
        show(&engine, &title);
    }
    crash(&engine);
    engine.reload();
    show(&engine, "address49");
    crash(&engine);
    engine.go_back();
    show(&engine, "address48");
    engine.go_forward();
    show(&engine, "address49");
    // The page that was lost is in the history behind the address that took its place.
    crash(&engine);
    engine.load(address("after"));
    show(&engine, "after");
    engine.go_back();
    show(&engine, "address49");
}

/// `preck-shell --multiprocess` runs its pages in content processes, each of them the program
/// itself started again. The run with no window is used, so this needs no display either.
#[cfg(any(target_os = "linux", target_os = "windows"))]
#[test]
fn the_option_multiprocess_starts_a_content_process() {
    let mut shell = Command::new(env!("CARGO_BIN_EXE_preck-shell"))
        .args(["--check-location", "--multiprocess"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("preck-shell starts");
    let started = Instant::now();
    let found = loop {
        if !content_processes(shell.id()).is_empty() {
            break true;
        }
        let ended = shell
            .try_wait()
            .expect("the state of preck-shell")
            .is_some();
        if ended || started.elapsed() > Duration::from_secs(90) {
            break false;
        }
        thread::sleep(Duration::from_millis(10));
    };
    // It may have ended by itself by now.
    let _ = shell.kill();
    let _ = shell.wait();
    assert!(found, "no content process was seen");
}
