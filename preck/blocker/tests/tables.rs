// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! BT1: the tables of `docs/design/blocker-lists.md` as tests, each against the code that does the
//! thing: the questions of section 5.3, the files of section 7.2, the starts of section 7.3, the
//! files named by an index of section 7.4, and the rows of section 9.4.

mod support;

use std::collections::HashSet;

use preck_blocker::blocker::{Offer, Source};
use preck_blocker::file::{self, Limits, Named, Rule, sha256_hex};
use preck_blocker::policy::{Cause, counted};
use preck_blocker::rules::Rules;
use preck_blocker::start::{Held, worth_fetching};
use preck_blocker::{Answer, Blocker, Question, RequestKind, State};
use serde_json::json;
use support::{Build, DATE, EASYLIST, UBLOCK, build, examples, good, gzip, lists};

fn model_rules() -> Rules {
    Rules::build(&[EASYLIST, UBLOCK, support::OWN]).0
}

// ---------- Section 5.3: rules at work ----------

#[test]
fn the_questions_of_section_5_3() {
    use RequestKind::{Background, Image, Other, Script};
    let rules = model_rules();
    #[rustfmt::skip]
    let questions: &[(&str, RequestKind, &str, Answer)] = &[
        ("https://ads.example/a.js", Script, "https://news.example/", Answer::Stop),
        ("https://ads.example/player.js", Script, "https://news.example/", Answer::LetGo),
        ("https://ads.example/needed.js", Script, "https://shop.example/", Answer::LetGo),
        ("https://ads.example/forced.js", Script, "https://news.example/", Answer::Stop),
        ("https://banners.example/b.png", Image, "https://news.example/", Answer::Stop),
        ("https://banners.example/b.png", Image, "https://banners.example/", Answer::LetGo),
        ("https://widgets.example/w.js", Script, "https://news.example/", Answer::Stop),
        ("https://widgets.example/w.js", Script, "https://shop.example/", Answer::LetGo),
        ("https://tracker.example/t.js", Script, "https://news.example/", Answer::Stop),
        ("https://tracker.example/pixel.gif", Image, "https://news.example/", Answer::LetGo),
        ("https://metrics.example/m?id=7", Background, "https://news.example/", Answer::LetGo),
        ("https://mobile-only.example/x.js", Script, "https://news.example/", Answer::LetGo),
        ("https://not-mobile.example/x.js", Script, "https://news.example/", Answer::Stop),
        ("https://two-names.example/x.js", Script, "https://news.example/", Answer::LetGo),
        ("https://other-names.example/x.js", Script, "https://news.example/", Answer::LetGo),
        ("https://old.example/x.js", Script, "https://news.example/", Answer::LetGo),
        ("https://later.example/x.js", Script, "https://news.example/", Answer::LetGo),
        ("https://example.org/app.js", Script, "https://example.org/", Answer::LetGo),
        ("stun:stun.ads.example:3478", Other, "https://news.example/", Answer::LetGo),
        // BL7: a rule of EasyList stops it, and the makers' own list withdraws the rule.
        ("https://pictures.example/p.png", Image, "https://shop.example/", Answer::LetGo),
    ];
    for (address, kind, page, expected) in questions {
        let got = rules.ask(&Question::new(*address, *kind, *page));
        assert_eq!(got, *expected, "{address} from {page}");
    }
    // BQ9: the same call's server, asked about by its host.
    let server = Question::for_call_server("stun.ads.example", "https://news.example/");
    assert_eq!(rules.ask(&server), Answer::Stop);
}

#[test]
fn a_hiding_rule_and_a_script_rule_are_not_used_and_stay_in_the_file() {
    // BK3: the lists hold rules of kinds this version does not use; they are not an error, and
    // the file keeps them byte for byte (BF3).
    let bytes = good();
    let accepted = file::read(&bytes, &Named::of(&bytes, DATE), None, &Limits::default())
        .expect("the good file passes");
    assert_eq!(accepted.file.texts[0], EASYLIST);
    assert_eq!(accepted.file.texts[1], UBLOCK);
    assert!(accepted.file.texts[0].contains("##.ad-banner"));
    assert!(accepted.file.texts[1].contains("##+js(set-constant"));
    // 3 rules under conditions that do not hold or cannot be read, 1 include; the lines of the
    // conditions themselves are counted apart (BK4, BK5).
    assert_eq!(accepted.built.skipped.under_condition, 3);
    assert_eq!(accepted.built.skipped.includes, 1);
}

#[test]
fn the_fixtures_are_the_models_lists() {
    let model = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/design/blocker-lists/model/examples.mjs"),
    )
    .expect("the model is in the repository");
    for (name, text) in [
        ("EASYLIST", EASYLIST),
        ("UBLOCK", UBLOCK),
        ("OWN", support::OWN),
    ] {
        let start = format!("const {name} = `");
        let at = model
            .find(&start)
            .unwrap_or_else(|| panic!("{name} is in the model")) +
            start.len();
        let end = model[at..].find("`;").expect("the list ends");
        assert_eq!(&model[at..at + end], text, "the model's {name}");
    }
}

// ---------- Section 7.2: files, worked ----------

fn refused(bytes: &[u8], named: &Named, in_use: Option<&str>) -> file::Refusal {
    match file::read(bytes, named, in_use, &Limits::default()) {
        Ok(_) => panic!("the file was used"),
        Err(refusal) => refusal,
    }
}

#[test]
fn the_files_of_section_7_2() {
    let good = good();
    let named_good = Named::of(&good, DATE);

    // Rows 1 and 2: used.
    let accepted = file::read(&good, &named_good, None, &Limits::default()).expect("row 1");
    assert_eq!(accepted.file.date, DATE);
    assert_eq!(accepted.file.lists.len(), 3);
    assert_eq!(accepted.file.examples.len(), 3);
    let later = build(Build {
        tamper: Some(&|contents, _| {
            contents["note"] = json!("an entry of a later year");
        }),
        ..Build::default()
    });
    file::read(&later, &Named::of(&later, DATE), None, &Limits::default()).expect("row 2");

    // Row 3: cut short by one byte, with the index naming the whole file.
    let short = &good[..good.len() - 1];
    let refusal = refused(short, &named_good, None);
    assert_eq!(refusal.rule, Rule::Bc1);
    assert!(refusal.why.contains("length"), "{refusal}");

    // Row 4: the same length, one byte changed.
    let mut changed = good.clone();
    let at = changed.len() - 9;
    changed[at] ^= 1;
    let refusal = refused(&changed, &named_good, None);
    assert_eq!(refusal.rule, Rule::Bc2);

    // Row 5: 16 MiB and one byte.
    let big = vec![0u8; 16 * 1024 * 1024 + 1];
    let refusal = refused(&big, &Named::of(&big, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc1);
    assert!(refusal.why.contains("larger"), "{refusal}");

    // Row 6: not packed.
    let unpacked = build(Build {
        pack: false,
        ..Build::default()
    });
    assert_eq!(
        refused(&unpacked, &Named::of(&unpacked, DATE), None).rule,
        Rule::Bc3
    );

    // Row 7: a small file that unpacks to more than 64 MiB.
    let bomb = gzip(&vec![0u8; 64 * 1024 * 1024 + 1]);
    assert!(bomb.len() < 1024 * 1024, "the bomb is small");
    let refusal = refused(&bomb, &Named::of(&bomb, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc3);
    assert!(refusal.why.contains("larger"), "{refusal}");

    // Row 8: `blocker-lists 2`.
    let second_form = build(Build {
        first_line: "blocker-lists 2",
        ..Build::default()
    });
    let refusal = refused(&second_form, &Named::of(&second_form, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc4);
    assert!(refusal.why.contains("does not know"), "{refusal}");

    // Row 9: a packed file of some other kind.
    let other = gzip("PK\u{3}\u{4} not a lists file\n".as_bytes());
    let refusal = refused(&other, &Named::of(&other, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc4);
    assert!(refusal.why.contains("does not begin"), "{refusal}");

    // Row 10: a table of contents cut off in the middle.
    let cut = gzip(
        format!(
            "{}\n{{\"format\":1,\"date\":\"2027-03-02\",\"lists\":[{{\"id\":\"easy\n",
            file::FIRST_LINE
        )
        .as_bytes(),
    );
    let refusal = refused(&cut, &Named::of(&cut, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("cannot be read"), "{refusal}");

    // Row 11: 33 lists.
    let many = build(Build {
        lists: (0..33)
            .map(|i| {
                let mut list = lists().remove(2);
                list.id = Box::leak(format!("list-{i}").into_boxed_str());
                list
            })
            .collect(),
        ..Build::default()
    });
    let refusal = refused(&many, &Named::of(&many, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("too few or too many"), "{refusal}");

    // Row 12: an example that names no page.
    let mut with_a_pageless_example = examples();
    with_a_pageless_example.push(support::ExampleSpec {
        address: "https://example.org/a.js",
        kind: "script",
        page: None,
        answer: "let go",
    });
    let pageless = build(Build {
        examples: with_a_pageless_example,
        ..Build::default()
    });
    let refusal = refused(&pageless, &Named::of(&pageless, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("cannot be read"), "{refusal}");

    // Row 13: 3 March where the index says 2 March.
    let wrong_date = build(Build {
        date: "2027-03-03",
        ..Build::default()
    });
    let refusal = refused(&wrong_date, &Named::of(&wrong_date, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("date"), "{refusal}");

    // Row 14: lengths one byte out.
    let lengths = build(Build {
        tamper: Some(&|contents, _| {
            let length = contents["lists"][2]["length"].as_u64().unwrap();
            contents["lists"][2]["length"] = json!(length + 1);
        }),
        ..Build::default()
    });
    let refusal = refused(&lengths, &Named::of(&lengths, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("do not fit"), "{refusal}");

    // Row 15: a list that is not the one its table of contents names.
    let swapped = build(Build {
        tamper: Some(&|contents, _| {
            contents["lists"][1]["sha256"] = contents["lists"][0]["sha256"].clone();
        }),
        ..Build::default()
    });
    let refusal = refused(&swapped, &Named::of(&swapped, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("is not the one"), "{refusal}");

    // Row 16: something after the last list.
    let trailing = build(Build {
        tamper: Some(&|_, bodies| bodies.push(b"||added-later.example^\n".to_vec())),
        ..Build::default()
    });
    let refusal = refused(&trailing, &Named::of(&trailing, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("do not fit"), "{refusal}");

    // Row 17: a list with no licence.
    let mut no_licence = lists();
    no_licence[1].licence = "";
    let no_licence = build(Build {
        lists: no_licence,
        ..Build::default()
    });
    let refusal = refused(&no_licence, &Named::of(&no_licence, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc6);
    assert!(refusal.why.contains("ublock-filters lacks"), "{refusal}");

    // Row 18: a list that is not text.
    let not_text = build(Build {
        tamper: Some(&|contents, bodies| {
            bodies[2] = vec![0xff, 0xfe, 0x00, 0x41];
            contents["lists"][1]["length"] = json!(4);
            contents["lists"][1]["sha256"] = json!(sha256_hex(&bodies[2]));
        }),
        ..Build::default()
    });
    let refusal = refused(&not_text, &Named::of(&not_text, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc6);
    assert!(refusal.why.contains("not text"), "{refusal}");

    // Row 19: the first list is not text and the second is not the one named: BC5 comes first.
    let both = build(Build {
        tamper: Some(&|contents, bodies| {
            bodies[1] = vec![0xff, 0xfe, 0x00, 0x41];
            contents["lists"][0]["length"] = json!(4);
            contents["lists"][0]["sha256"] = json!(sha256_hex(&bodies[1]));
            contents["lists"][1]["sha256"] = contents["lists"][2]["sha256"].clone();
        }),
        ..Build::default()
    });
    let refusal = refused(&both, &Named::of(&both, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("is not the one"), "{refusal}");

    // Row 20: a good file of 2 March while the blocker has lists of 9 March.
    assert_eq!(
        refused(&good, &named_good, Some("2027-03-09")).rule,
        Rule::Bc7
    );

    // Row 21: an example that says that style.css is stopped.
    let mut wrong_answer = examples();
    wrong_answer[2].answer = "stop";
    let wrong_answer = build(Build {
        examples: wrong_answer,
        ..Build::default()
    });
    let refusal = refused(&wrong_answer, &Named::of(&wrong_answer, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc8);
    assert!(refusal.why.contains("comes out wrong"), "{refusal}");
    assert!(
        refusal
            .why
            .contains("https://example.org/style.css should be \"stop\" and is \"let go\""),
        "{refusal}"
    );

    // Row 22: a new rule stops style.css.
    let new_rule = build(Build {
        lists: support::lists_with_easylist(format!("{EASYLIST}||example.org^\n")),
        ..Build::default()
    });
    let refusal = refused(&new_rule, &Named::of(&new_rule, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc8);
    assert!(
        refusal
            .why
            .contains("https://example.org/style.css should be \"let go\" and is \"stop\""),
        "{refusal}"
    );

    // Row 23: lists that hold comments only.
    let comments_only = build(Build {
        lists: lists()
            .into_iter()
            .map(|mut list| {
                list.text = "! nothing\n".to_owned();
                list
            })
            .collect(),
        ..Build::default()
    });
    let refusal = refused(&comments_only, &Named::of(&comments_only, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc8);
    assert!(refusal.why.contains("no rule"), "{refusal}");

    // Row 24: no examples.
    let no_examples = build(Build {
        examples: Vec::new(),
        ..Build::default()
    });
    let refusal = refused(&no_examples, &Named::of(&no_examples, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc8);
    assert!(refusal.why.contains("no example of each"), "{refusal}");

    // Row 25: a file as it was before the notices were added: its table of contents names none,
    // and the lists follow it.
    let before_notices = build(Build {
        tamper: Some(&|contents, parts| {
            contents.as_object_mut().unwrap().remove("notices");
            parts[0].clear();
        }),
        ..Build::default()
    });
    let refusal = refused(&before_notices, &Named::of(&before_notices, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(refusal.why.contains("names no notices"), "{refusal}");

    // Row 26: the notices have one letter changed, at the same length.
    let changed_notices = build(Build {
        tamper: Some(&|_, parts| parts[0][0] = b'n'),
        ..Build::default()
    });
    let refusal = refused(&changed_notices, &Named::of(&changed_notices, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(
        refusal
            .why
            .contains("notices are not those that its table of contents names"),
        "{refusal}"
    );

    // Row 27: the table of contents gives the notices one byte too many.
    let one_too_many = build(Build {
        tamper: Some(&|contents, _| {
            let length = contents["notices"]["length"].as_u64().unwrap();
            contents["notices"]["length"] = json!(length + 1);
        }),
        ..Build::default()
    });
    let refusal = refused(&one_too_many, &Named::of(&one_too_many, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc5);
    assert!(
        refusal
            .why
            .contains("notices are not those that its table of contents names"),
        "{refusal}"
    );

    // Row 28: notices that are not text, and that the table of contents names rightly.
    let notices_not_text = build(Build {
        tamper: Some(&|contents, parts| {
            parts[0] = vec![0xff, 0xfe, 0x00, 0x41];
            contents["notices"]["length"] = json!(4);
            contents["notices"]["sha256"] = json!(sha256_hex(&parts[0]));
        }),
        ..Build::default()
    });
    let refusal = refused(&notices_not_text, &Named::of(&notices_not_text, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc6);
    assert!(refusal.why.contains("notices are not text"), "{refusal}");

    // Row 29: a list with no copyright line in the table of contents.
    let mut no_copyright = lists();
    no_copyright[1].copyright = "";
    let no_copyright = build(Build {
        lists: no_copyright,
        ..Build::default()
    });
    let refusal = refused(&no_copyright, &Named::of(&no_copyright, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc6);
    assert!(
        refusal.why.contains("ublock-filters lacks") && refusal.why.contains("copyright line"),
        "{refusal}"
    );

    // Not a row of the table, but a rule of BC6: no place for the files, and a second licence
    // address that is not an address.
    let mut no_files = lists();
    no_files[2].files_at = "";
    let no_files = build(Build {
        lists: no_files,
        ..Build::default()
    });
    let refusal = refused(&no_files, &Named::of(&no_files, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc6);
    assert!(refusal.why.contains("own lacks"), "{refusal}");
    let mut bad_second = lists();
    bad_second[0].second_licence_at = Some("not an address");
    let bad_second = build(Build {
        lists: bad_second,
        ..Build::default()
    });
    let refusal = refused(&bad_second, &Named::of(&bad_second, DATE), None);
    assert_eq!(refusal.rule, Rule::Bc6);
    assert!(refusal.why.contains("second licence address"), "{refusal}");

    // The table of contents is checked whole (BC5) before anyone asks whether the notices are
    // text (BC6): notices that are not text and a list that is not the one named come out as the
    // second.
    let both = build(Build {
        tamper: Some(&|contents, parts| {
            parts[0] = vec![0xff, 0xfe, 0x00, 0x41];
            contents["notices"]["length"] = json!(4);
            contents["notices"]["sha256"] = json!(sha256_hex(&parts[0]));
            contents["lists"][1]["sha256"] = contents["lists"][2]["sha256"].clone();
        }),
        ..Build::default()
    });
    assert_eq!(
        refused(&both, &Named::of(&both, DATE), None).rule,
        Rule::Bc5
    );
}

#[test]
fn the_notices_are_handed_on_as_they_were() {
    let bytes = good();
    let accepted = file::read(&bytes, &Named::of(&bytes, DATE), None, &Limits::default()).unwrap();
    assert_eq!(accepted.file.notices, support::NOTICES);
    let easylist = &accepted.file.lists[0];
    assert_eq!(
        easylist.second_licence_at.as_deref(),
        Some("https://creativecommons.org/licenses/by-sa/3.0/")
    );
    assert_eq!(easylist.files_at, "https://github.com/easylist/easylist");
    assert!(accepted.file.lists[1].second_licence_at.is_none());
}

#[test]
fn every_list_comes_out_of_the_file_as_it_went_in() {
    // BF3: byte for byte, in order.
    let bytes = good();
    let accepted = file::read(&bytes, &Named::of(&bytes, DATE), None, &Limits::default()).unwrap();
    let expected: Vec<String> = lists().into_iter().map(|list| list.text).collect();
    assert_eq!(accepted.file.texts, expected);
}

// ---------- Section 7.3: at a start ----------

fn file_of(date: &str, damaged: bool) -> Vec<u8> {
    let mut bytes = build(Build {
        date,
        ..Build::default()
    });
    if damaged {
        let at = bytes.len() / 2;
        bytes[at] ^= 0x55;
    }
    bytes
}

/// A source whose file was damaged after it was accepted: the file's name has what it was
/// accepted with (BC2).
fn source_of(dir: &std::path::Path, name: &str, date: &str, damaged: bool) -> Source {
    let whole = file_of(date, false);
    let named = Named::of(&whole, date);
    let on_disk = file_of(date, damaged);
    let path = dir.join(name);
    std::fs::write(&path, on_disk).unwrap();
    Source { path, named }
}

#[test]
fn the_starts_of_section_7_3() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();

    // A new profile: no file in the profile, the file inside the browser passes.
    let state = Blocker::start(
        vec![
            Source {
                path: d.join("no-such-file"),
                named: Named::of(b"", "2027-03-09"),
            },
            source_of(d, "inside-0302", "2027-03-02", false),
        ],
        None,
    )
    .wait_for_start();
    assert_eq!(date_of(&state), Some("2027-03-02"), "{state:?}");

    // Lists of 9 March were fetched.
    let state = Blocker::start(
        vec![
            source_of(d, "profile-0309", "2027-03-09", false),
            source_of(d, "inside-0302", "2027-03-02", false),
        ],
        None,
    )
    .wait_for_start();
    assert_eq!(date_of(&state), Some("2027-03-09"));

    // The browser was updated, and now holds lists of 20 March.
    let state = Blocker::start(
        vec![
            source_of(d, "profile-0309", "2027-03-09", false),
            source_of(d, "inside-0320", "2027-03-20", false),
        ],
        None,
    )
    .wait_for_start();
    assert_eq!(date_of(&state), Some("2027-03-20"));

    // The file in the profile is damaged.
    let state = Blocker::start(
        vec![
            source_of(d, "profile-bad", "2027-03-09", true),
            source_of(d, "inside-0302", "2027-03-02", false),
        ],
        None,
    )
    .wait_for_start();
    assert_eq!(date_of(&state), Some("2027-03-02"));

    // The file inside the browser is damaged.
    let state = Blocker::start(
        vec![
            source_of(d, "profile-0309", "2027-03-09", false),
            source_of(d, "inside-bad", "2027-03-02", true),
        ],
        None,
    )
    .wait_for_start();
    assert_eq!(date_of(&state), Some("2027-03-09"));

    // Both are damaged: not working (SE6), and every request is let go.
    let blocker = Blocker::start(
        vec![
            source_of(d, "profile-bad", "2027-03-09", true),
            source_of(d, "inside-bad", "2027-03-02", true),
        ],
        None,
    );
    assert!(matches!(blocker.wait_for_start(), State::NotWorking(_)));
    assert_eq!(
        blocker.ask(&Question::new(
            "https://ads.example/a.js",
            RequestKind::Script,
            "https://news.example/"
        )),
        Answer::LetGo
    );

    // A new profile, and the file inside the browser is damaged.
    let state = Blocker::start(
        vec![
            Source {
                path: d.join("no-such-file"),
                named: Named::of(b"", "2027-03-09"),
            },
            source_of(d, "inside-bad", "2027-03-02", true),
        ],
        None,
    )
    .wait_for_start();
    assert!(matches!(state, State::NotWorking(_)), "{state:?}");
}

fn date_of(state: &State) -> Option<&str> {
    match state {
        State::Ready { date, .. } => Some(date),
        _ => None,
    }
}

// ---------- Section 7.4: before a file is fetched ----------

#[test]
fn the_index_names_a_file_of_section_7_4() {
    let limits = Limits::default();
    let held = Held {
        date: "2027-03-02".into(),
        sha256: "a".repeat(64),
    };
    let named = |sha: &str, length: u64, date: &str| Named {
        length,
        sha256: sha.repeat(64),
        date: date.into(),
    };
    let none = HashSet::new();
    let yes = |named: &Named, unusable: &HashSet<String>| {
        worth_fetching(named, Some(&held), unusable, &limits).0
    };
    // The file the browser holds.
    assert!(!yes(&named("a", 100, "2027-03-02"), &none));
    // Another file, of 9 March; another of the same day.
    assert!(yes(&named("b", 100, "2027-03-09"), &none));
    assert!(yes(&named("b", 100, "2027-03-02"), &none));
    // A file of 20 MiB.
    assert!(!yes(&named("b", 20 * 1024 * 1024, "2027-03-09"), &none));
    // A file of 1 March.
    assert!(!yes(&named("b", 100, "2027-03-01"), &none));
    // A file that arrived once as named, and failed a later check.
    let unusable: HashSet<String> = ["b".repeat(64)].into();
    assert!(!yes(&named("b", 100, "2027-03-09"), &unusable));
    // With no lists in use only the size and the failed files count.
    assert!(worth_fetching(&named("b", 100, "2020-01-01"), None, &none, &limits).0);
}

// ---------- Section 9.4: worked ----------

/// What happens (as the table says it), its steps, and what the table says came of it: how many
/// times the blocker was asked, how many requests went out, how many were blocked on the page,
/// and how many were added to the total of all tabs.
type Row = (&'static str, Vec<Step>, u32, u32, u32, u32);

enum Step {
    /// The blocker is asked; `sends` requests go out if it lets the request go.
    Ask {
        question: Question,
        cause: Cause,
        sends: u32,
    },
    /// The blocker is not asked (the tab's own document; blocking off for the site).
    NotAsked { sends: u32 },
    /// Newer lists, which stop `late.example`, are put to use.
    NewLists,
}

fn stopped(host: &str) -> Question {
    Question::new(
        format!("https://{host}/x.js"),
        RequestKind::Script,
        "https://news.example/",
    )
}

fn ask(question: Question, cause: Cause, sends: u32) -> Step {
    Step::Ask {
        question,
        cause,
        sends,
    }
}

#[test]
fn the_rows_of_section_9_4() {
    let page_script = |host: &str| stopped(host);
    // (what happens, steps, asked, goes out, blocked on this page, added to the total)
    let rows: Vec<Row> = vec![
        (
            "1: a script in the page's text, which the lists stop: read ahead, then asked for by the page",
            vec![
                ask(page_script("ads.example"), Cause::ReadAhead, 1),
                ask(page_script("ads.example"), Cause::Page, 0),
            ],
            2,
            0,
            1,
            1,
        ),
        (
            "2: the same script, which the lists let go",
            vec![
                ask(page_script("example.org"), Cause::ReadAhead, 1),
                ask(page_script("example.org"), Cause::Page, 0),
            ],
            2,
            1,
            0,
            0,
        ),
        (
            "3: a script's request to another site that needs a preflight, let go",
            vec![ask(page_script("example.org"), Cause::Page, 2)],
            1,
            2,
            0,
            0,
        ),
        (
            "4: the same request, stopped",
            vec![ask(page_script("ads.example"), Cause::Page, 2)],
            1,
            0,
            1,
            1,
        ),
        (
            "5: /favicon.ico of a site whose icon the lists stop",
            vec![ask(
                Question::new(
                    "https://ads.example/favicon.ico",
                    RequestKind::Image,
                    "https://ads.example/",
                ),
                Cause::Page,
                1,
            )],
            1,
            0,
            1,
            1,
        ),
        (
            "6: a file marked preload and then used by the page; the lists stop it",
            vec![
                ask(page_script("ads.example"), Cause::Page, 1),
                ask(page_script("ads.example"), Cause::Page, 1),
            ],
            2,
            0,
            2,
            2,
        ),
        (
            "7: a report to an address that the lists stop",
            vec![ask(
                Question::new(
                    "https://ads.example/report",
                    RequestKind::Report,
                    "https://news.example/",
                ),
                Cause::Page,
                1,
            )],
            1,
            0,
            1,
            1,
        ),
        (
            "8: a kept copy is used and refreshed in the background; the lists let it go",
            vec![
                ask(page_script("example.org"), Cause::Page, 0),
                ask(page_script("example.org"), Cause::Refresh, 1),
            ],
            2,
            1,
            0,
            0,
        ),
        (
            "9: the same, and newer lists that stop the address were put to use in between",
            vec![
                ask(page_script("late.example"), Cause::Page, 0),
                Step::NewLists,
                ask(page_script("late.example"), Cause::Refresh, 1),
            ],
            2,
            0,
            0,
            0,
        ),
        (
            "10: a request that was let go is redirected to an address the lists stop",
            vec![
                ask(page_script("example.org"), Cause::Page, 1),
                ask(page_script("ads.example"), Cause::Page, 1),
            ],
            2,
            1,
            1,
            1,
        ),
        (
            "11: a service worker asks for a stopped address between visits",
            vec![ask(page_script("ads.example"), Cause::ServiceWorker, 1)],
            1,
            0,
            0,
            1,
        ),
        (
            "12: a call's server on a host that the lists stop outright",
            vec![ask(
                Question::for_call_server("stun.ads.example", "https://news.example/"),
                Cause::Page,
                1,
            )],
            1,
            0,
            1,
            1,
        ),
        (
            "13: a page sends its tab to an address on a host that the lists stop outright",
            vec![Step::NotAsked { sends: 1 }],
            0,
            1,
            0,
            0,
        ),
        (
            "14: blocking is off for the site: a file read ahead, a report, and a script's request with its preflight",
            vec![
                Step::NotAsked { sends: 1 },
                Step::NotAsked { sends: 1 },
                Step::NotAsked { sends: 2 },
            ],
            0,
            4,
            0,
            0,
        ),
    ];

    let first = good();
    let later = build(Build {
        date: "2027-03-09",
        lists: support::lists_with_easylist(format!("{EASYLIST}||late.example^\n")),
        ..Build::default()
    });
    for (name, steps, asked, goes_out, on_page, in_total) in rows {
        let blocker = Blocker::starting();
        let accepted =
            file::read(&first, &Named::of(&first, DATE), None, &Limits::default()).unwrap();
        assert!(blocker.install(accepted));
        let (mut times_asked, mut out, mut page, mut total) = (0, 0, 0, 0);
        for step in steps {
            match step {
                Step::Ask {
                    question,
                    cause,
                    sends,
                } => {
                    times_asked += 1;
                    let answer = blocker.ask(&question);
                    // BQ8: for a stopped request, nothing goes out.
                    if answer == Answer::LetGo {
                        out += sends;
                    }
                    let counted = counted(cause, answer);
                    page += counted.on_page;
                    total += counted.in_total;
                },
                Step::NotAsked { sends } => out += sends,
                Step::NewLists => {
                    let result = blocker.offer(&later, &Named::of(&later, "2027-03-09"));
                    assert!(matches!(result, Offer::Accepted { .. }), "{result:?}");
                },
            }
        }
        assert_eq!(
            (times_asked, out, page, total),
            (asked, goes_out, on_page, in_total),
            "row {name}"
        );
    }
}
