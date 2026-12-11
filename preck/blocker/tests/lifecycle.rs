// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! BT4 (a file that fails), BT5 (the first moment), BT8 (an old version and a new file), and the
//! check that nothing in this crate reaches for the network.

mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use preck_blocker::blocker::{Offer, Source};
use preck_blocker::file::{self, Limits, Named, Rule, sha256_hex};
use preck_blocker::{Answer, Blocker, Question, RequestKind, State};
use serde_json::json;
use support::{Build, DATE, EASYLIST, build, examples, good, gzip, lists};

fn script(host: &str) -> Question {
    Question::new(
        format!("https://{host}/x.js"),
        RequestKind::Script,
        "https://news.example/",
    )
}

fn source_in(dir: &Path, name: &str, bytes: &[u8], date: &str) -> Source {
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    Source {
        path,
        named: Named::of(bytes, date),
    }
}

// ---------- BT4: a file that fails ----------

/// The files of section 7.2 that the index names, and so that arrive: each with the check that
/// stops it. Rows 3 and 4 are files that did not arrive as named; the rest did.
fn failing_files() -> Vec<(&'static str, Vec<u8>, Rule)> {
    let mut unpacked = build(Build {
        pack: false,
        ..Build::default()
    });
    let mut files = vec![("not packed", std::mem::take(&mut unpacked), Rule::Bc3)];
    files.push((
        "a form that is not known",
        build(Build {
            first_line: "blocker-lists 2",
            ..Build::default()
        }),
        Rule::Bc4,
    ));
    files.push((
        "a table of contents that says another day",
        build(Build {
            date: "2027-03-03",
            ..Build::default()
        }),
        Rule::Bc5,
    ));
    files.push((
        "a list with no licence",
        build(Build {
            lists: {
                let mut lists = lists();
                lists[1].licence = "";
                lists
            },
            ..Build::default()
        }),
        Rule::Bc6,
    ));
    files.push((
        "an example that comes out wrong",
        build(Build {
            examples: {
                let mut examples = examples();
                examples[2].answer = "stop";
                examples
            },
            ..Build::default()
        }),
        Rule::Bc8,
    ));
    files.push((
        "lists that hold comments only",
        build(Build {
            lists: lists()
                .into_iter()
                .map(|mut list| {
                    list.text = "! nothing\n".into();
                    list
                })
                .collect(),
            ..Build::default()
        }),
        Rule::Bc8,
    ));
    files
}

#[test]
fn a_file_that_fails_changes_nothing_and_is_not_asked_for_twice() {
    let blocker = Blocker::starting();
    let first = good();
    let accepted = file::read(&first, &Named::of(&first, DATE), None, &Limits::default()).unwrap();
    assert!(blocker.install(accepted));
    let before = blocker.state();
    assert!(matches!(before, State::Ready { .. }));

    for (what, bytes, rule) in failing_files() {
        // The index names the file with the day the blocker holds (and the other file's own
        // length and SHA-256), so that it is fetched: "another file of the same day".
        let named = Named::of(&bytes, DATE);
        assert!(
            blocker.worth_fetching(&named).0,
            "{what}: it is fetched the first time"
        );

        let result = blocker.offer(&bytes, &named);
        match result {
            Offer::Refused(ref refusal) => assert_eq!(refusal.rule, rule, "{what}: {refusal}"),
            Offer::Accepted { .. } => panic!("{what}: the file was used"),
        }
        // The blocker goes on with the lists it had.
        assert_eq!(blocker.state(), before, "{what}");
        assert_eq!(blocker.ask(&script("ads.example")), Answer::Stop, "{what}");
        assert_eq!(blocker.ask(&script("example.org")), Answer::LetGo, "{what}");
        // It arrived as the index names it, and this version could not use it: not again (BC10).
        assert!(
            !blocker.worth_fetching(&named).0,
            "{what}: it is not fetched a second time"
        );
    }
}

#[test]
fn a_file_that_did_not_arrive_as_named_is_tried_again() {
    // BC10: rows 3 and 4 of section 7.2. The file failed BC1 or BC2, so it is a failed check in
    // the sense of own requests and is fetched again; nothing is remembered against it.
    let blocker = Blocker::starting();
    let first = good();
    let accepted = file::read(&first, &Named::of(&first, DATE), None, &Limits::default()).unwrap();
    assert!(blocker.install(accepted));

    let newer = build(Build {
        date: "2027-03-09",
        ..Build::default()
    });
    let named = Named::of(&newer, "2027-03-09");
    assert!(blocker.worth_fetching(&named).0);
    let cut = &newer[..newer.len() - 1];
    match blocker.offer(cut, &named) {
        Offer::Refused(refusal) => assert_eq!(refusal.rule, Rule::Bc1),
        other => panic!("{other:?}"),
    }
    assert!(blocker.worth_fetching(&named).0, "tried again");
    // And the whole file, when it arrives, is used (BC11).
    assert!(matches!(
        blocker.offer(&newer, &named),
        Offer::Accepted { .. }
    ));
}

#[test]
fn newer_lists_are_put_to_use_whole_and_the_blocker_never_goes_backwards() {
    let blocker = Blocker::starting();
    let first = good();
    let accepted = file::read(&first, &Named::of(&first, DATE), None, &Limits::default()).unwrap();
    assert!(blocker.install(accepted));
    assert_eq!(blocker.ask(&script("late.example")), Answer::LetGo);

    let newer = build(Build {
        date: "2027-03-09",
        lists: support::lists_with_easylist(format!("{EASYLIST}||late.example^\n")),
        ..Build::default()
    });
    assert_eq!(
        blocker.offer(&newer, &Named::of(&newer, "2027-03-09")),
        Offer::Accepted {
            date: "2027-03-09".into()
        }
    );
    assert_eq!(blocker.ask(&script("late.example")), Answer::Stop);

    // BC7: the older file does not replace them.
    match blocker.offer(&first, &Named::of(&first, DATE)) {
        Offer::Refused(refusal) => assert_eq!(refusal.rule, Rule::Bc7),
        other => panic!("{other:?}"),
    }
    assert_eq!(blocker.ask(&script("late.example")), Answer::Stop);
}

// ---------- BT5: the first moment ----------

#[test]
fn nothing_goes_out_towards_a_stopped_host_while_the_lists_are_being_read() {
    let dir = tempfile::tempdir().unwrap();
    let bytes = good();
    let source = source_in(dir.path(), "lists.gz", &bytes, DATE);

    // Reading the lists is made slow. Pages that were restored at the start ask at once, from
    // several threads, and each request that is let go is "sent".
    let slow = Duration::from_millis(400);
    let started = Instant::now();
    let blocker = Blocker::start(vec![source], Some(slow));
    assert_eq!(blocker.state(), State::Starting);

    let sent = Arc::new(AtomicU32::new(0));
    let mut threads = Vec::new();
    for host in [
        "ads.example",
        "ads.example",
        "example.org",
        "tracker.example",
    ] {
        let blocker = blocker.clone();
        let sent = Arc::clone(&sent);
        threads.push(std::thread::spawn(move || {
            let answer = blocker.ask(&script(host));
            if answer == Answer::LetGo {
                sent.fetch_add(1, Ordering::SeqCst);
            }
            (host, answer, Instant::now())
        }));
    }
    for thread in threads {
        let (host, answer, at) = thread.join().unwrap();
        assert!(
            at.duration_since(started) >= slow - Duration::from_millis(50),
            "{host}: it was answered before the lists were read"
        );
        let expected = if host == "example.org" {
            Answer::LetGo
        } else {
            Answer::Stop
        };
        assert_eq!(answer, expected, "{host}");
    }
    // Only the request to a host that the lists let go was sent.
    assert_eq!(sent.load(Ordering::SeqCst), 1);
}

#[test]
fn a_request_that_waits_is_let_go_when_it_is_known_that_the_blocker_cannot_start() {
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = good();
    let at = bytes.len() / 2;
    bytes[at] ^= 0x55;
    let named = Named::of(&good(), DATE);
    let path = dir.path().join("damaged.gz");
    std::fs::write(&path, &bytes).unwrap();
    let blocker = Blocker::start(
        vec![Source { path, named }],
        Some(Duration::from_millis(100)),
    );
    // BQ1: it waits "until it is known that it cannot start".
    assert_eq!(blocker.ask(&script("ads.example")), Answer::LetGo);
    assert!(matches!(blocker.state(), State::NotWorking(_)));
}

// ---------- BT8: an old version and a new file ----------

const GOLDEN: &str = "tests/fixtures/model-lists-1.gz";

fn golden_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(GOLDEN)
}

#[test]
fn the_file_of_the_first_version_is_read() {
    // The golden file is the lists file as the first version of this crate reads it. Later
    // versions are shown to read it too (BF1). Setting UPDATE_GOLDEN writes it (see the
    // README of the fixtures); the unpacked text is compared, not the packed bytes, since a
    // packing library may change its output.
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(golden_path(), good()).unwrap();
    }
    let golden = std::fs::read(golden_path()).expect("the golden file is in the repository");
    let named = Named::of(&golden, DATE);
    let accepted = file::read(&golden, &named, None, &Limits::default())
        .expect("a later version has to read the file of the first");
    assert_eq!(accepted.file.lists.len(), 3);
    assert_eq!(accepted.file.texts[0], EASYLIST);
    // The golden file's own unpacked content is what the builder makes today.
    let mut now = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&good()[..]), &mut now).unwrap();
    let mut then = Vec::new();
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(&golden[..]), &mut then).unwrap();
    assert_eq!(
        then, now,
        "the model's lists changed: see the README of the fixtures"
    );
}

#[test]
fn a_file_of_a_later_year_is_read_by_this_version() {
    // BF1: new entries in the table of contents, new kinds of rule in a list, and a new option
    // of a rule are skipped, not an error, so that the oldest supported version reads the file
    // of the day. This stands in for that version until there are two.
    let future_list = "! Title: A list of 2031\n\
        ||ads.example^$a-kind-of-2031\n\
        ||ads.example^$removeparam=utm_source\n\
        ads.example#$#a-rule-kind-of-2031\n\
        ||ads.example^\n";
    let mut with_future = lists();
    with_future.push({
        let mut list = lists().remove(2);
        list.id = "later";
        list.text = future_list.to_owned();
        list
    });
    let bytes = build(Build {
        lists: with_future,
        tamper: Some(&|contents, _| {
            contents["note"] = json!("an entry of a later year");
            contents["lists"][0]["colour"] = json!("blue");
            contents["examples"][0]["why"] = json!("a field of a later year");
        }),
        ..Build::default()
    });
    let accepted = file::read(&bytes, &Named::of(&bytes, DATE), None, &Limits::default())
        .expect("the file of a later year is used");
    assert_eq!(accepted.file.lists.len(), 4);
    let blocker = Blocker::starting();
    assert!(blocker.install(accepted));
    // The rule it can read still stops; the rest is skipped.
    assert_eq!(blocker.ask(&script("ads.example")), Answer::Stop);
    assert_eq!(sha256_hex(b"x").len(), 64);
}

#[test]
fn a_file_with_a_notices_part_is_not_read_by_this_version() {
    // Issue #252 adds a part before the lists. Until the form says how, a file that has one is
    // read as a table of contents followed by lists that do not fit, and is refused whole: it
    // does not make the blocker use a wrong list. When #252 lands this test is replaced by
    // the one that reads the notices.
    let mut unpacked = Vec::new();
    std::io::Read::read_to_end(
        &mut flate2::read::GzDecoder::new(&good()[..]),
        &mut unpacked,
    )
    .unwrap();
    let toc_end = unpacked
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'\n')
        .map(|(at, _)| at)
        .nth(1)
        .unwrap();
    let mut with_notices = unpacked[..=toc_end].to_vec();
    with_notices.extend_from_slice(b"NOTICES\nsome words of a notice\n");
    with_notices.extend_from_slice(&unpacked[toc_end + 1..]);
    let bytes = gzip(&with_notices);
    let result = file::read(&bytes, &Named::of(&bytes, DATE), None, &Limits::default());
    assert_eq!(result.err().map(|refusal| refusal.rule), Some(Rule::Bc5));
}

// ---------- The crate opens no connection ----------

#[test]
fn no_source_of_this_crate_reaches_for_the_network() {
    // There is no host yet, and the blocker reads a local file. The words below are the ways
    // into the network; none is used in `src/` (the hook names the engine's own types only).
    let words = [
        "std::net",
        "TcpStream",
        "UdpSocket",
        "TcpListener",
        "reqwest",
        "hyper",
        "curl",
        "ureq",
        "tokio::net",
    ];
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut checked = 0;
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for line in text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
        {
            for word in words {
                assert!(!line.contains(word), "{}: {line}", path.display());
            }
        }
        checked += 1;
    }
    assert!(checked >= 8);
}
