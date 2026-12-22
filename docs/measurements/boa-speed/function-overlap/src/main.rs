// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How much of the functions of one site are also functions of another site (issue #561, "Inventions").
//!
//! ```text
//! function-overlap RECORDING FROZEN_TSV [--again OTHER_RECORDING] [--skip 066,067]
//! function-overlap RECORDING FROZEN_TSV --library [--skip 066,067]
//! function-overlap RECORDING FROZEN_TSV --skim
//! ```
//!
//! `--skip` leaves sites out (see `overlap.py`: twelve entries of the list are one site).
//!
//! A bundle is rarely the same file on two sites, but it holds the same libraries. This parses every
//! recorded script with Boa and compares the *functions*, in two ways: by their exact text, and by their
//! text with the names replaced by numbers in the order in which they first appear (a minifier gives the
//! same library other names in every bundle). Property names, strings and numbers are kept as they are.
//!
//! For a script, the largest functions that have a partner are counted, and what is inside them is not
//! counted again. A partner is a function on another site; with `--again`, a function of the same site
//! in the other recording. Functions shorter than 100 code units are not compared.
//!
//! `--library` asks what a browser would gain that ships common functions. It takes them from every
//! second site and looks for them on the *other* heavy sites, because the browser cannot know the site
//! that a user will visit.
//!
//! `--skim` holds `skim.rs`, which finds the ends of functions without a grammar, against the parser.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use boa_ast::expression::literal::ObjectMethodDefinition;
use boa_ast::function::{
    ArrowFunction, AsyncArrowFunction, AsyncFunctionDeclaration, AsyncFunctionExpression,
    AsyncGeneratorDeclaration, AsyncGeneratorExpression, FunctionDeclaration, FunctionExpression,
    GeneratorDeclaration, GeneratorExpression,
};
use boa_ast::scope::Scope;
use boa_ast::visitor::{VisitWith, Visitor};
use boa_ast::{LinearSpan, Position, Spanned};
use boa_interner::Interner;
use boa_parser::{Parser, Source};

mod skim;

const LEAST: usize = 100;

struct Function {
    start: usize,
    end: usize,
    exact: u64,
    renamed: u64,
}

struct Script {
    length: usize,
    /// Outermost first, in the order of the text.
    functions: Vec<Function>,
}

#[derive(Default)]
struct Spans {
    all: Vec<(usize, usize)>,
    /// Where the body of an arrow function starts.
    arrow_bodies: HashMap<(usize, usize), Position>,
}

impl Spans {
    fn add(&mut self, span: LinearSpan) {
        self.all.push((span.start().pos(), span.end().pos()));
    }
}

macro_rules! visit {
    ($($name:ident: $node:ty $(, $arrow:ident)?);* $(;)?) => {
        $(fn $name(&mut self, node: &'ast $node) -> ControlFlow<()> {
            let span = node.linear_span();
            self.add(span);
            $(self.arrow_bodies.insert((span.start().pos(), span.end().pos()), node.$arrow().span().start());)?
            node.visit_with(self)
        })*
    };
}

impl<'ast> Visitor<'ast> for Spans {
    type BreakTy = ();

    fn visit_function_expression(&mut self, node: &'ast FunctionExpression) -> ControlFlow<()> {
        if let Some(span) = node.linear_span() {
            self.add(span);
        }
        node.visit_with(self)
    }

    visit! {
        visit_function_declaration: FunctionDeclaration;
        visit_generator_expression: GeneratorExpression;
        visit_generator_declaration: GeneratorDeclaration;
        visit_async_function_expression: AsyncFunctionExpression;
        visit_async_function_declaration: AsyncFunctionDeclaration;
        visit_async_generator_expression: AsyncGeneratorExpression;
        visit_async_generator_declaration: AsyncGeneratorDeclaration;
        visit_arrow_function: ArrowFunction, body;
        visit_async_arrow_function: AsyncArrowFunction, body;
        visit_object_method_definition: ObjectMethodDefinition;
    }
}

fn is_name(unit: u16) -> bool {
    unit > 127
        || matches!(unit as u8, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$' | b'\\')
}

const KEYWORDS: &[&str] = &[
    "arguments", "async", "await", "break", "case", "catch", "class", "const", "continue", "debugger",
    "default", "delete", "do", "else", "extends", "false", "finally", "for", "function", "get", "if",
    "in", "instanceof", "let", "new", "null", "of", "return", "set", "static", "super", "switch", "this",
    "throw", "true", "try", "typeof", "undefined", "var", "void", "while", "with", "yield",
];

/// A sum of the text in which each name counts as the number of its first appearance. It reads tokens
/// without a grammar: a property name is a name after `.`, or one before `:` that follows `{` or `,`.
/// Where that guess is wrong it is wrong in the same way in both copies, or two copies are missed.
fn renamed(text: &[u16], keywords: &HashSet<Vec<u16>>) -> u64 {
    let mut hasher = DefaultHasher::new();
    let mut names: HashMap<&[u16], u32> = HashMap::new();
    let mut before = 0_u16;
    let mut at = 0;
    while at < text.len() {
        let unit = text[at];
        if unit == u16::from(b'"') || unit == u16::from(b'\'') {
            let start = at;
            at += 1;
            while at < text.len() && text[at] != unit {
                at += if text[at] == u16::from(b'\\') { 2 } else { 1 };
            }
            at = (at + 1).min(text.len());
            text[start..at].hash(&mut hasher);
            before = unit;
        } else if is_name(unit) {
            let start = at;
            while at < text.len() && is_name(text[at]) {
                at += 1;
            }
            let name = &text[start..at];
            let property = before == u16::from(b'.')
                || (text.get(at) == Some(&u16::from(b':'))
                    && (before == u16::from(b'{') || before == u16::from(b',')));
            if property || (unit < 128 && (unit as u8).is_ascii_digit()) || keywords.contains(name) {
                name.hash(&mut hasher);
            } else {
                let next = names.len() as u32;
                (0xFFFF_u16, *names.entry(name).or_insert(next)).hash(&mut hasher);
            }
            before = u16::from(b'a');
        } else {
            if !matches!(unit, 9 | 10 | 13 | 32) {
                unit.hash(&mut hasher);
                before = unit;
            }
            at += 1;
        }
    }
    hasher.finish()
}

fn read_script(path: &Path, keywords: &HashSet<Vec<u16>>) -> Option<Script> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut interner = Interner::default();
    let parsed = Parser::new(Source::from_bytes(text.as_bytes()))
        .parse_script(&Scope::new_global(), &mut interner);
    let mut spans = Spans::default();
    if let Ok(script) = &parsed {
        let _ = script.visit_with(&mut spans);
    }
    let functions = spans
        .all
        .into_iter()
        .filter(|(start, end)| end.saturating_sub(*start) >= LEAST && *end <= units.len())
        .map(|(start, end)| {
            let text = &units[start..end];
            let mut hasher = DefaultHasher::new();
            text.hash(&mut hasher);
            Function { start, end, exact: hasher.finish(), renamed: renamed(text, keywords) }
        })
        .collect();
    Some(Script { length: units.len(), functions })
}

/// The position of the site and the path of every script.
fn list(recording: &Path) -> Vec<(String, PathBuf)> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    for site in std::fs::read_dir(recording.join("scripts")).expect("a recording").flatten() {
        let position = site.file_name().to_string_lossy().into_owned();
        for file in std::fs::read_dir(site.path()).expect("a site").flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if name.ends_with(".js") && name != "site.js" {
                files.push((position.clone(), file.path()));
            }
        }
    }
    files.sort();
    files
}

/// position -> its scripts
fn read(recording: &Path) -> HashMap<String, Vec<Script>> {
    let keywords: HashSet<Vec<u16>> =
        KEYWORDS.iter().map(|word| word.encode_utf16().collect()).collect();
    let files = list(recording);
    let next = AtomicUsize::new(0);
    let result: Mutex<HashMap<String, Vec<Script>>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..12 {
            // The parser goes one level deeper for each level of the script.
            let work = || {
                while let Some((position, path)) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(script) = read_script(path, &keywords) {
                        result.lock().unwrap().entry(position.clone()).or_default().push(script);
                    }
                }
            };
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(scope, work)
                .expect("a thread");
        }
    });
    result.into_inner().unwrap()
}

/// The largest functions of `script` for which `partner` holds.
fn largest(script: &Script, partner: impl Fn(&Function) -> bool) -> Vec<&Function> {
    let mut functions: Vec<&Function> = script.functions.iter().collect();
    functions.sort_by_key(|function| (function.start, usize::MAX - function.end));
    let mut until = 0;
    functions.retain(|function| {
        let taken = function.start >= until && partner(function);
        if taken {
            until = function.end;
        }
        taken
    });
    functions
}

/// Code units of `script` in the largest functions for which `partner` holds.
fn covered(script: &Script, partner: impl Fn(&Function) -> bool) -> usize {
    largest(script, partner).iter().map(|function| function.end - function.start).sum()
}

type Key = fn(&Function) -> u64;
const KEYS: [(&str, Key); 2] =
    [("the exact text", |f| f.exact), ("the text with the names numbered", |f| f.renamed)];

/// A library made from every second site, and how much of the other heavy sites is in it.
fn library(sites: &HashMap<String, Vec<Script>>, heavy: &HashSet<String>) {
    let mut positions: Vec<&String> = sites.keys().collect();
    positions.sort();
    let (known, visited): (Vec<_>, Vec<_>) = positions.iter().enumerate().partition(|(at, _)| at % 2 == 0);
    let visited: Vec<&Script> = visited
        .into_iter()
        .filter(|(_, position)| heavy.contains(**position))
        .flat_map(|(_, position)| &sites[*position])
        .collect();
    let whole: usize = visited.iter().map(|script| script.length).sum();
    println!("## a library from {} sites, on {:.1} million code units of the others", known.len(), whole as f64 / 1e6);
    for (name, key) in KEYS {
        let mut on: HashMap<u64, HashSet<&str>> = HashMap::new();
        for (_, position) in &known {
            for function in sites[**position].iter().flat_map(|script| &script.functions) {
                on.entry(key(function)).or_default().insert(position);
            }
        }
        // hash -> (code units in all its copies, code units of one, the functions inside it)
        let mut shared: HashMap<u64, (usize, usize, Vec<u64>)> = HashMap::new();
        for script in known.iter().flat_map(|(_, position)| &sites[**position]) {
            for function in largest(script, |f| on[&key(f)].len() >= 2) {
                let length = function.end - function.start;
                shared
                    .entry(key(function))
                    .or_insert_with(|| {
                        let inside = |f: &&Function| f.start >= function.start && f.end <= function.end;
                        (0, length, script.functions.iter().filter(inside).map(key).collect())
                    })
                    .0 += length;
            }
        }
        let all: usize = shared.values().map(|entry| entry.0).sum();
        let mut ranked: Vec<_> = shared.into_values().collect();
        ranked.sort_by_key(|entry| usize::MAX - entry.0);
        for part in [0.5, 0.8, 0.9] {
            let mut sum = 0;
            let count = ranked.iter().take_while(|entry| {
                let more = (sum as f64) < all as f64 * part;
                sum += entry.0;
                more
            });
            println!("{name}: {} functions are {:.0}% of what those sites share", count.count(), part * 100.0);
        }
        for size in [100, 1_000, 10_000, 100_000, usize::MAX] {
            let chosen = &ranked[..size.min(ranked.len())];
            let hashes: HashSet<u64> = chosen.iter().flat_map(|entry| &entry.2).copied().collect();
            let text: usize = chosen.iter().map(|entry| entry.1).sum();
            let found: usize = visited.iter().map(|script| covered(script, |f| hashes.contains(&key(f)))).sum();
            println!(
                "{name}: {} functions, {:.1} million code units to ship: {:.1}% of the other sites",
                chosen.len(), text as f64 / 1e6, found as f64 / whole as f64 * 100.0
            );
            if size >= ranked.len() {
                break;
            }
        }
    }
}

/// Whether the character at `position` of `text` is a `{`.
fn is_brace(text: &str, position: Position) -> bool {
    let (mut line, mut column) = (1, 1);
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if (line, column) == (position.line_number(), position.column_number()) {
            return character == '{';
        }
        let line_end = matches!(character, '\n' | '\u{2028}' | '\u{2029}')
            || (character == '\r' && characters.peek() != Some(&'\n'));
        (line, column) = if line_end { (line + 1, 1) } else { (line, column + 1) };
    }
    false
}

/// `skim.rs` against the parser, on one thread.
///
/// Boa gives an arrow function without braces whose body ends in a template with `${}` a span that ends
/// at the last `}` of the template. Such a function has no brace to find and is counted apart.
fn skim_all(recording: &Path, heavy: &HashSet<String>) {
    let (mut scripts, mut refused, mut bytes) = (0, 0, 0);
    let (mut functions, mut missed, mut templates) = (0, 0, 0);
    let mut time = std::time::Duration::ZERO;
    for (position, path) in list(recording) {
        if !heavy.contains(&position) {
            continue;
        }
        let text = String::from_utf8_lossy(&std::fs::read(&path).expect("a script")).into_owned();
        let mut interner = Interner::default();
        let Ok(script) = Parser::new(Source::from_bytes(text.as_bytes()))
            .parse_script(&Scope::new_global(), &mut interner)
        else {
            continue;
        };
        let started = std::time::Instant::now();
        let pairs = skim::braces(text.as_bytes());
        time += started.elapsed();
        scripts += 1;
        bytes += text.len();
        // The parser counts code units of UTF-16, the skimmer bytes.
        let mut units = 0;
        let mut unit_at = vec![0_u32; text.len()];
        for (at, character) in text.char_indices() {
            unit_at[at] = units;
            units += character.len_utf16() as u32;
        }
        let ends: HashMap<u32, u32> = pairs
            .iter()
            .flatten()
            .map(|(open, close)| (unit_at[*close as usize], unit_at[*open as usize]))
            .collect();
        let source: Vec<u16> = text.encode_utf16().collect();
        let mut spans = Spans::default();
        let _ = script.visit_with(&mut spans);
        let mut wrong = Vec::new();
        for (start, end) in spans.all {
            if source.get(end - 1) != Some(&u16::from(b'}')) {
                continue;
            }
            let found = ends.get(&(end as u32 - 1)).is_some_and(|open| *open as usize >= start);
            if !found && spans.arrow_bodies.get(&(start, end)).is_some_and(|body| !is_brace(&text, *body)) {
                templates += 1;
                continue;
            }
            functions += 1;
            if !found {
                wrong.push(start);
            }
        }
        refused += usize::from(pairs.is_none());
        missed += wrong.len();
        if let Some(first) = wrong.first() {
            println!(
                "{}: {} functions missed, the first at {first}, {}",
                path.display(), wrong.len(), if pairs.is_none() { "the braces do not add up" } else { "no error" }
            );
        }
    }
    println!("{scripts} scripts, {refused} of them given up; {functions} functions that end in a brace, {missed} missed; {templates} arrow functions that end in a template");
    println!("{:.1} million bytes in {:.0} ms", bytes as f64 / 1e6, time.as_secs_f64() * 1000.0);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let recording = PathBuf::from(&args[0]);
    let frozen = std::fs::read_to_string(&args[1]).expect("frozen.tsv");
    let skip: HashSet<&str> = args
        .iter()
        .position(|arg| arg == "--skip")
        .map(|at| args[at + 1].split(',').collect())
        .unwrap_or_default();
    let heavy: HashSet<String> = frozen
        .lines()
        .skip(1)
        .filter_map(|line| line.split('\t').next())
        .filter(|position| !skip.contains(position))
        .map(str::to_owned)
        .collect();
    if args.iter().any(|arg| arg == "--skim") {
        // The parser goes one level deeper for each level of the script.
        let work = move || skim_all(&recording, &heavy);
        std::thread::Builder::new().stack_size(256 << 20).spawn(work).expect("a thread").join().expect("no panic");
        return;
    }
    let mut sites = read(&recording);
    sites.retain(|position, _| !skip.contains(position.as_str()));
    if args.iter().any(|arg| arg == "--library") {
        library(&sites, &heavy);
        return;
    }
    let again = args.iter().position(|arg| arg == "--again").map(|at| read(Path::new(&args[at + 1])));

    let all: HashSet<String> = sites.keys().cloned().collect();
    for (title, chosen) in [("all recorded sites", &all), ("the heavy sites", &heavy)] {
        let whole: usize =
            chosen.iter().filter_map(|p| sites.get(p)).flatten().map(|script| script.length).sum();
        println!("## {title}: {} sites, {:.1} million code units", chosen.len(), whole as f64 / 1e6);
        for (name, key) in KEYS {
            let mut on: HashMap<u64, HashSet<&str>> = HashMap::new();
            for (position, scripts) in &sites {
                for function in scripts.iter().flat_map(|script| &script.functions) {
                    on.entry(key(function)).or_default().insert(position);
                }
            }
            for least in [2, 3, 5, 10] {
                let sum: usize = chosen
                    .iter()
                    .filter_map(|p| sites.get(p))
                    .flatten()
                    .map(|script| covered(script, |f| on[&key(f)].len() >= least))
                    .sum();
                println!("{name}: in functions on {least} or more sites: {:.1}%", sum as f64 / whole as f64 * 100.0);
            }
            if let Some(again) = &again {
                let (mut sum, mut base) = (0, 0);
                for position in chosen {
                    let (Some(scripts), Some(then)) = (sites.get(position), again.get(position)) else {
                        continue;
                    };
                    let known: HashSet<u64> =
                        then.iter().flat_map(|script| &script.functions).map(key).collect();
                    for script in scripts {
                        base += script.length;
                        sum += covered(script, |f| known.contains(&key(f)));
                    }
                }
                println!("{name}: in functions the site also had in the other recording: {:.1}%", sum as f64 / base as f64 * 100.0);
            }
        }
    }
}
