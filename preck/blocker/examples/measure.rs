// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The measurement behind `docs/decisions/0005-blocker-library.md`: how long it takes to build the
//! rules from about 6 MB of lists (BF6, BQ1), with the library and with a small matcher of our own.
//!
//! **No real list is used (BL5).** The lists are made up here, from the counts of
//! `docs/design/blocker-lists/model/measured.json`: for each of the six lists of the first file the
//! same number of bytes and lines, the same number of rules that stop, that let go, that name a
//! copy, and of each kind that is not used, with the same share of lines under conditions. The
//! names are random letters; the shapes of the rules are the common shapes of the real lists. The
//! build time depends on the number and shapes of rules and not on what the names say, but a real
//! list was not read, and the numbers must be taken again on the real lists when BL5 allows (the
//! decision record says so).
//!
//! Run it with `--release`; a debug build is several times slower and says nothing about the
//! program a person runs:
//!
//! ```sh
//! cargo run --release -p preck-blocker --example measure
//! ```

use std::collections::HashMap;
use std::time::{Duration, Instant};

use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions, RuleTypes};
use adblock::request::Request;
use preck_blocker::request::{Answer, Question, RequestKind};
use preck_blocker::rules::{self, Rules};

// ---------- the made-up lists ----------

struct Shape {
    id: &'static str,
    bytes: usize,
    lines: usize,
    stop: usize,
    allow: usize,
    stand_in: usize,
    copy_only: usize,
    changed: usize,
    policy: usize,
    other_change: usize,
    hide: usize,
    script: usize,
    html: usize,
    conditions: usize,
}

// From measured.json, `lists` with `first: true`.
const SHAPES: &[Shape] = &[
    Shape {
        id: "easylist",
        bytes: 2_172_106,
        lines: 83_142,
        stop: 57_196,
        allow: 751,
        stand_in: 8,
        copy_only: 0,
        changed: 0,
        policy: 2,
        other_change: 0,
        hide: 24_907,
        script: 0,
        html: 0,
        conditions: 0,
    },
    Shape {
        id: "easyprivacy",
        bytes: 1_529_137,
        lines: 57_817,
        stop: 56_091,
        allow: 862,
        stand_in: 30,
        copy_only: 1,
        changed: 0,
        policy: 2,
        other_change: 0,
        hide: 6,
        script: 44,
        html: 1,
        conditions: 0,
    },
    Shape {
        id: "ublock-filters",
        bytes: 1_940_755,
        lines: 26_308,
        stop: 3_701,
        allow: 1_825,
        stand_in: 657,
        copy_only: 367,
        changed: 39,
        policy: 65,
        other_change: 41,
        hide: 7_418,
        script: 9_556,
        html: 379,
        conditions: 725,
    },
    Shape {
        id: "ublock-privacy",
        bytes: 141_017,
        lines: 2_230,
        stop: 1_051,
        allow: 3,
        stand_in: 36,
        copy_only: 1,
        changed: 216,
        policy: 17,
        other_change: 184,
        hide: 20,
        script: 341,
        html: 14,
        conditions: 54,
    },
    Shape {
        id: "ublock-unbreak",
        bytes: 179_000,
        lines: 2_887,
        stop: 368,
        allow: 1_234,
        stand_in: 242,
        copy_only: 92,
        changed: 9,
        policy: 4,
        other_change: 1,
        hide: 288,
        script: 317,
        html: 19,
        conditions: 51,
    },
    Shape {
        id: "ublock-quick-fixes",
        bytes: 72_275,
        lines: 451,
        stop: 64,
        allow: 22,
        stand_in: 14,
        copy_only: 4,
        changed: 0,
        policy: 0,
        other_change: 1,
        hide: 85,
        script: 171,
        html: 5,
        conditions: 32,
    },
];

struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        // SplitMix64: a fixed seed gives the same lists every time.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn word(&mut self, length: usize) -> String {
        (0..length)
            .map(|_| (b'a' + self.below(26) as u8) as char)
            .collect()
    }
}

const TLDS: &[&str] = &[
    "example",
    "test",
    "invalid",
    "example.com",
    "example.net",
    "example.org",
];
const TYPES: &[&str] = &[
    "script",
    "image",
    "stylesheet",
    "xmlhttprequest",
    "subdocument",
    "font",
    "media",
    "other",
];

fn host(random: &mut Random) -> String {
    let labels = 1 + random.below(2);
    let mut host = String::new();
    for _ in 0..labels {
        let length = 3 + random.below(9);
        host.push_str(&random.word(length));
        host.push('.');
    }
    host.push_str(TLDS[random.below(TLDS.len())]);
    host
}

fn options(random: &mut Random, allow_domain: bool) -> String {
    match random.below(10) {
        0..=3 => String::new(),
        4..=5 => "$third-party".to_owned(),
        6 => format!("${}", TYPES[random.below(TYPES.len())]),
        7 => format!("${},third-party", TYPES[random.below(TYPES.len())]),
        8 if allow_domain => format!("$domain={}|{}", host(random), host(random)),
        _ => format!(
            "${},domain=~{}",
            TYPES[random.below(TYPES.len())],
            host(random)
        ),
    }
}

/// One rule that stops or lets go, in a shape that real lists have, `extra` letters long in its path.
fn network_rule(random: &mut Random, extra: usize) -> String {
    let path = random.word(extra);
    match random.below(100) {
        0..=54 => format!("||{}^{}", host(random), options(random, true)),
        55..=79 => format!("||{}/{}/*{}", host(random), path, options(random, true)),
        80..=91 => format!("/{}_{}.{}", path, random.word(3), options(random, false)),
        92..=96 => format!("|https://{}/{}", host(random), path),
        _ => format!("/{}[0-9]+/$script", path),
    }
}

fn make_list(shape: &Shape, random: &mut Random) -> String {
    let mut lines: Vec<String> = Vec::with_capacity(shape.lines);
    lines.push("[Adblock Plus 2.0]".into());
    lines.push(format!("! Title: made-up {}", shape.id));
    // Make the lines as long as the real ones were on average: the path of a rule has letters
    // added until the list is the size of the real list.
    let average = shape.bytes / shape.lines;
    let extra = |random: &mut Random| (average / 2 + random.below(average + 1)).saturating_sub(27);
    for _ in 0..shape.stop {
        let e = extra(random);
        lines.push(network_rule(random, e));
    }
    for _ in 0..shape.allow {
        let e = extra(random);
        lines.push(format!("@@{}", network_rule(random, e)));
    }
    for _ in 0..shape.stand_in {
        lines.push(format!("||{}^$script,redirect=noop.js", host(random)));
    }
    for _ in 0..shape.copy_only {
        lines.push(format!("||{}^$image,redirect-rule=1x1.gif", host(random)));
    }
    for _ in 0..shape.changed + shape.other_change {
        lines.push(format!(
            "||{}^$removeparam={}",
            host(random),
            random.word(4)
        ));
    }
    for _ in 0..shape.policy {
        lines.push(format!("||{}^$csp=script-src 'self'", host(random)));
    }
    for _ in 0..shape.hide {
        match random.below(3) {
            0 => {
                let e = 5 + extra(random) / 2;
                lines.push(format!("##.{}", random.word(e)))
            },
            1 => {
                let (h, e) = (host(random), 6 + extra(random) / 2);
                lines.push(format!("{h}##.{}", random.word(e)))
            },
            _ => {
                let (h, e) = (host(random), 6 + extra(random) / 2);
                lines.push(format!("{h}###{}", random.word(e)))
            },
        }
    }
    for _ in 0..shape.script {
        let (h, e) = (host(random), 8 + extra(random) / 2);
        lines.push(format!("{h}##+js(set-constant, {}, false)", random.word(e)));
    }
    for _ in 0..shape.html {
        lines.push(format!(
            "{}##^script:has-text({})",
            host(random),
            random.word(6)
        ));
    }
    // The lines of conditions: a third of the count is `!#if`, a third `!#else`, a third
    // `!#endif`, around rules that stop.
    for _ in 0..shape.conditions / 3 {
        let at = random.below(lines.len().max(3) - 2) + 2;
        let name = ["env_mobile", "env_firefox", "ext_ublock"][random.below(3)];
        lines.insert(at, format!("!#if {name}"));
        lines.insert(at + 1, network_rule(random, 12));
        lines.insert(at + 2, "!#else".into());
        lines.insert(at + 3, network_rule(random, 12));
        lines.insert(at + 4, "!#endif".into());
    }
    let mut text = lines.join("\n");
    text.push('\n');
    text
}

// ---------- the small matcher of our own ----------
//
// For the first version's kinds of rule (BK1, BK3) and no more: rules that stop and let go, with
// `*`, `^`, `|` and `||`; the options of a kind of request, `third-party`, `domain=`, `important`
// and `badfilter`. No regular expressions, no `redirect` handling beyond treating it as a stop. It is
// here to be measured and to show what the work would be, not to be used.

#[derive(Clone)]
struct OwnRule {
    pattern: String,
    host_anchor: bool,
    start_anchor: bool,
    end_anchor: bool,
    allow: bool,
    important: bool,
    third_party: Option<bool>,
    types: u16,
    domains: Vec<(String, bool)>,
}

#[derive(Default)]
struct Own {
    by_host: HashMap<String, Vec<OwnRule>>,
    by_token: HashMap<String, Vec<OwnRule>>,
    rest: Vec<OwnRule>,
    rules: usize,
}

fn type_bit(name: &str) -> Option<u16> {
    TYPES.iter().position(|t| *t == name).map(|i| 1 << i)
}

fn own_parse(line: &str) -> Option<OwnRule> {
    let line = line.trim();
    if line.is_empty() ||
        line.starts_with('!') ||
        line.starts_with('[') ||
        line.contains("##") ||
        line.contains("#@#") ||
        line.contains("#?#")
    {
        return None;
    }
    let (allow, line) = match line.strip_prefix("@@") {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let (pattern, opts) = match line.rfind('$') {
        Some(at) if !line.ends_with('$') && !line[at..].contains('/') => {
            (&line[..at], Some(&line[at + 1..]))
        },
        _ => (line, None),
    };
    if pattern.starts_with('/') && pattern.ends_with('/') && pattern.len() > 2 {
        return None; // a regular expression: not read
    }
    let mut rule = OwnRule {
        pattern: String::new(),
        host_anchor: false,
        start_anchor: false,
        end_anchor: false,
        allow,
        important: false,
        third_party: None,
        types: 0,
        domains: Vec::new(),
    };
    if let Some(opts) = opts {
        for option in opts.split(',') {
            let (name, value) = option.split_once('=').map_or((option, ""), |(n, v)| (n, v));
            match name {
                "third-party" | "3p" => rule.third_party = Some(true),
                "~third-party" | "1p" => rule.third_party = Some(false),
                "important" => rule.important = true,
                "domain" => {
                    rule.domains = value
                        .split('|')
                        .map(|d| (d.trim_start_matches('~').to_owned(), d.starts_with('~')))
                        .collect()
                },
                "redirect" => {},
                other => rule.types |= type_bit(other)?, // a kind of option this matcher cannot read: skipped (BK2)
            }
        }
    }
    let mut pattern = pattern;
    if let Some(rest) = pattern.strip_prefix("||") {
        rule.host_anchor = true;
        pattern = rest;
    } else if let Some(rest) = pattern.strip_prefix('|') {
        rule.start_anchor = true;
        pattern = rest;
    }
    if let Some(rest) = pattern.strip_suffix('|') {
        rule.end_anchor = true;
        pattern = rest;
    }
    rule.pattern = pattern.to_ascii_lowercase();
    Some(rule)
}

impl Own {
    fn build(texts: &[String]) -> Own {
        let mut own = Own::default();
        for text in texts {
            let (kept, _) = preck_blocker::conditions::prepare(text);
            for line in kept.lines() {
                let Some(rule) = own_parse(line) else {
                    continue;
                };
                own.rules += 1;
                if rule.host_anchor {
                    let end = rule
                        .pattern
                        .find(['/', '^', '*', ':'])
                        .unwrap_or(rule.pattern.len());
                    own.by_host
                        .entry(rule.pattern[..end].to_owned())
                        .or_default()
                        .push(rule);
                } else if let Some(token) = rule
                    .pattern
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|t| t.len() >= 3)
                    .max_by_key(|t| t.len())
                {
                    own.by_token
                        .entry(token.to_owned())
                        .or_default()
                        .push(rule.clone());
                } else {
                    own.rest.push(rule);
                }
            }
        }
        own
    }

    fn matches(
        rule: &OwnRule,
        url: &str,
        host: &str,
        third_party: bool,
        kind: u16,
        page_host: &str,
    ) -> bool {
        if rule.types != 0 && rule.types & kind == 0 {
            return false;
        }
        if let Some(wanted) = rule.third_party &&
            wanted != third_party
        {
            return false;
        }
        if !rule.domains.is_empty() {
            let on = |d: &str| page_host == d || page_host.ends_with(&format!(".{d}"));
            let positive: Vec<_> = rule.domains.iter().filter(|(_, not)| !*not).collect();
            if rule.domains.iter().any(|(d, not)| *not && on(d)) ||
                (!positive.is_empty() && !positive.iter().any(|(d, _)| on(d)))
            {
                return false;
            }
        }
        let haystack: &str = if rule.host_anchor {
            // from the start of the host or after a dot in it
            let mut at = 0;
            loop {
                let rest = &url[url.find(host).unwrap_or(0) + at..];
                if glob(&rule.pattern, rest, false) {
                    return true;
                }
                match host[at..].find('.') {
                    Some(dot) if at + dot + 1 < host.len() => at += dot + 1,
                    _ => return false,
                }
            }
        } else {
            url
        };
        if rule.start_anchor {
            return glob(&rule.pattern, haystack, rule.end_anchor);
        }
        (0..=haystack.len())
            .filter(|i| haystack.is_char_boundary(*i))
            .any(|i| glob(&rule.pattern, &haystack[i..], rule.end_anchor))
    }

    fn ask(&self, url: &str, page: &str, kind: &str) -> Answer {
        let host = url
            .split("://")
            .nth(1)
            .and_then(|r| r.split(['/', '?', ':']).next())
            .unwrap_or("");
        let page_host = page
            .split("://")
            .nth(1)
            .and_then(|r| r.split(['/', '?', ':']).next())
            .unwrap_or("");
        let site = |h: &str| h.rsplitn(3, '.').take(2).collect::<Vec<_>>().join(".");
        let third_party = site(host) != site(page_host);
        let kind = type_bit(kind).unwrap_or(0);
        let mut candidates: Vec<&OwnRule> = Vec::new();
        let mut at = 0;
        loop {
            if let Some(rules) = self.by_host.get(&host[at..]) {
                candidates.extend(rules);
            }
            match host[at..].find('.') {
                Some(dot) => at += dot + 1,
                None => break,
            }
        }
        let lower = url.to_ascii_lowercase();
        for token in lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| t.len() >= 3)
        {
            if let Some(rules) = self.by_token.get(token) {
                candidates.extend(rules);
            }
        }
        candidates.extend(&self.rest);
        let (mut stops, mut important, mut allows) = (false, false, false);
        for rule in candidates {
            if Own::matches(rule, &lower, host, third_party, kind, page_host) {
                if rule.allow {
                    allows = true
                } else {
                    stops = true;
                    important |= rule.important
                }
            }
        }
        if stops && (important || !allows) {
            Answer::Stop
        } else {
            Answer::LetGo
        }
    }
}

/// `*` matches anything, `^` a separator or the end; the pattern has to match at the start.
fn glob(pattern: &str, text: &str, anchored_end: bool) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    fn go(p: &[u8], t: &[u8], end: bool) -> bool {
        match p.split_first() {
            None => !end || t.is_empty(),
            Some((b'*', rest)) => (0..=t.len()).any(|i| go(rest, &t[i..], end)),
            Some((b'^', rest)) => match t.split_first() {
                None => go(rest, t, end),
                Some((c, tail))
                    if !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'%')) =>
                {
                    go(rest, tail, end)
                },
                _ => false,
            },
            Some((c, rest)) => t.first() == Some(c) && go(rest, &t[1..], end),
        }
    }
    go(p, t, anchored_end)
}

// ---------- measuring ----------

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn memory_kib(field: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with(field))
                .map(str::to_owned)
        })
        .and_then(|line| line.split_whitespace().nth(1).and_then(|n| n.parse().ok()))
        .unwrap_or(0)
}

fn time<T>(runs: usize, mut work: impl FnMut() -> T) -> (Duration, T) {
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..runs {
        let started = Instant::now();
        let value = work();
        times.push(started.elapsed());
        last = Some(value);
    }
    (median(times), last.unwrap())
}

fn main() {
    let mut random = Random(0x5eed_0248);
    let texts: Vec<String> = SHAPES
        .iter()
        .map(|shape| make_list(shape, &mut random))
        .collect();
    let bytes: usize = texts.iter().map(String::len).sum();
    let lines: usize = texts.iter().map(|text| text.lines().count()).sum();
    println!(
        "made-up lists: {} lists, {} bytes ({:.2} MB), {} lines (the six real lists: 6,034,290 bytes, 172,835 lines)",
        texts.len(),
        bytes,
        bytes as f64 / 1e6,
        lines
    );
    let runs = 7;

    // A: the library, through our crate: conditions worked out (BK4), network rules only (BK3).
    let before = memory_kib("VmRSS:");
    let (library, (rules_built, built)) = time(runs, || Rules::build(&texts));
    let after = memory_kib("VmRSS:");
    println!(
        "A  adblock, through preck-blocker (conditions + library)    : {:>8.1} ms (median of {runs}); skipped under conditions {}, includes {}",
        library.as_secs_f64() * 1e3,
        built.skipped.under_condition,
        built.skipped.includes
    );
    println!(
        "   resident memory before {before} KiB, after {after} KiB (peak {} KiB)",
        memory_kib("VmHWM:")
    );
    let (prepare, _) = time(runs, || {
        texts
            .iter()
            .map(|t| preck_blocker::conditions::prepare(t).0.len())
            .sum::<usize>()
    });
    println!(
        "   of which our conditions step                              : {:>8.1} ms",
        prepare.as_secs_f64() * 1e3
    );
    let (readable, readable_count) = time(3, || rules::count_rules_that_can_be_read(&texts));
    println!(
        "   rules the library can read: {readable_count} (counted in {:.1} ms)",
        readable.as_secs_f64() * 1e3
    );

    // A2: the library with every kind of rule, hiding rules too (what the library does by default).
    let (all_kinds, _) = time(runs, || {
        let mut set = FilterSet::new(false);
        for text in &texts {
            let (kept, _) = preck_blocker::conditions::prepare(text);
            set.add_filter_list(
                kept,
                ParseOptions {
                    rule_types: RuleTypes::All,
                    ..ParseOptions::default()
                },
            );
        }
        Engine::new_with_filter_set(set)
    });
    println!(
        "A2 adblock, rules of every kind kept (not what we use)       : {:>8.1} ms",
        all_kinds.as_secs_f64() * 1e3
    );

    // A3: the library's own compiled form, to see whether the first version needs one (BF6).
    let mut set = FilterSet::new(false);
    for text in &texts {
        let (kept, _) = preck_blocker::conditions::prepare(text);
        set.add_filter_list(
            kept,
            ParseOptions {
                rule_types: RuleTypes::NetworkOnly,
                ..ParseOptions::default()
            },
        );
    }
    let engine = Engine::new_with_filter_set(set);
    let (serialise, compiled) = time(runs, || engine.serialize());
    let (deserialise, _) = time(runs, || {
        let mut fresh = Engine::default();
        fresh
            .deserialize(&compiled)
            .expect("the compiled form loads");
        fresh
    });
    println!(
        "A3 the library's compiled form: {} bytes; written in {:.1} ms; loaded in {:.1} ms (against {:.1} ms to build)",
        compiled.len(),
        serialise.as_secs_f64() * 1e3,
        deserialise.as_secs_f64() * 1e3,
        library.as_secs_f64() * 1e3
    );

    // B: a small matcher of our own.
    let (own_time, own) = time(runs, || Own::build(&texts));
    println!(
        "B  a small matcher of our own (BK1, BK3 kinds only)          : {:>8.1} ms (median of {runs}); {} rules read",
        own_time.as_secs_f64() * 1e3,
        own.rules
    );

    if cfg!(debug_assertions) {
        println!(
            "asking is measured in release builds only: the small matcher's questions are slow in a debug build"
        );
        return;
    }
    // Asking: 200,000 questions, half of them for hosts that a rule of the lists names.
    let mut random = Random(0xa5c);
    let mut questions = Vec::new();
    let named: Vec<&str> = texts
        .iter()
        .flat_map(|text| text.lines())
        .filter_map(|line| line.strip_prefix("||"))
        .filter_map(|rest| rest.split(['^', '/', '$']).next())
        .collect();
    for i in 0..200_000usize {
        let h = if i % 2 == 0 {
            named[random.below(named.len())].to_owned()
        } else {
            host(&mut random)
        };
        let (address, kind) = match i % 4 {
            0 => (format!("https://{h}/{}/a.js", random.word(6)), "script"),
            1 => (
                format!("https://cdn.{h}/{}.png?x={}", random.word(8), i),
                "image",
            ),
            2 => (
                format!("https://{h}/api/v1/{}", random.word(10)),
                "xmlhttprequest",
            ),
            _ => (format!("https://www.{h}/"), "stylesheet"),
        };
        questions.push((address, kind));
    }
    let kind_of = |word: &str| match word {
        "script" => RequestKind::Script,
        "image" => RequestKind::Image,
        "xmlhttprequest" => RequestKind::Background,
        _ => RequestKind::Stylesheet,
    };
    let started = Instant::now();
    let mut stopped_a = 0;
    for (address, kind) in &questions {
        if rules_built.ask(&Question::new(
            address.as_str(),
            kind_of(kind),
            "https://news.example/",
        )) == Answer::Stop
        {
            stopped_a += 1;
        }
    }
    let ask_a = started.elapsed();
    let started = Instant::now();
    let mut stopped_b = 0;
    for (address, kind) in &questions {
        if own.ask(address, "https://news.example/", kind) == Answer::Stop {
            stopped_b += 1;
        }
    }
    let ask_b = started.elapsed();
    println!(
        "asking {} questions: A {:.2} us each ({} stopped), B {:.2} us each ({} stopped)",
        questions.len(),
        ask_a.as_secs_f64() * 1e6 / questions.len() as f64,
        stopped_a,
        ask_b.as_secs_f64() * 1e6 / questions.len() as f64,
        stopped_b
    );

    // The library on its own, without our crate in between: how much does the seam cost?
    let request = Request::new(
        "https://example.org/a.js",
        "https://news.example/",
        "script",
        "GET",
    )
    .unwrap();
    let started = Instant::now();
    for _ in 0..200_000 {
        let _ = engine.check_network_request(&request);
    }
    println!(
        "library alone, one address, {:.2} us each",
        started.elapsed().as_secs_f64() * 1e6 / 200_000.0
    );
}
