// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How much of the functions of one site are also functions of another site (issue #561, "Inventions").
//!
//! ```text
//! function-overlap RECORDING FROZEN_TSV [--again OTHER_RECORDING] [--skip 066,067]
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

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use boa_ast::LinearSpan;
use boa_ast::expression::literal::ObjectMethodDefinition;
use boa_ast::function::{
    ArrowFunction, AsyncArrowFunction, AsyncFunctionDeclaration, AsyncFunctionExpression,
    AsyncGeneratorDeclaration, AsyncGeneratorExpression, FunctionDeclaration, FunctionExpression,
    GeneratorDeclaration, GeneratorExpression,
};
use boa_ast::scope::Scope;
use boa_ast::visitor::{VisitWith, Visitor};
use boa_interner::Interner;
use boa_parser::{Parser, Source};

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
struct Spans(Vec<(usize, usize)>);

impl Spans {
    fn add(&mut self, span: LinearSpan) {
        self.0.push((span.start().pos(), span.end().pos()));
    }
}

macro_rules! visit {
    ($($name:ident: $node:ty),* $(,)?) => {
        $(fn $name(&mut self, node: &'ast $node) -> ControlFlow<()> {
            self.add(node.linear_span());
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
        visit_function_declaration: FunctionDeclaration,
        visit_generator_expression: GeneratorExpression,
        visit_generator_declaration: GeneratorDeclaration,
        visit_async_function_expression: AsyncFunctionExpression,
        visit_async_function_declaration: AsyncFunctionDeclaration,
        visit_async_generator_expression: AsyncGeneratorExpression,
        visit_async_generator_declaration: AsyncGeneratorDeclaration,
        visit_arrow_function: ArrowFunction,
        visit_async_arrow_function: AsyncArrowFunction,
        visit_object_method_definition: ObjectMethodDefinition,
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
        .0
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

/// position -> its scripts
fn read(recording: &Path) -> HashMap<String, Vec<Script>> {
    let keywords: HashSet<Vec<u16>> =
        KEYWORDS.iter().map(|word| word.encode_utf16().collect()).collect();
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

/// Code units of `script` in the largest functions for which `partner` holds.
fn covered(script: &Script, partner: impl Fn(&Function) -> bool) -> usize {
    let mut functions: Vec<&Function> = script.functions.iter().collect();
    functions.sort_by_key(|function| (function.start, usize::MAX - function.end));
    let (mut sum, mut until) = (0, 0);
    for function in functions {
        if function.start >= until && partner(function) {
            sum += function.end - function.start;
            until = function.end;
        }
    }
    sum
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
    let mut sites = read(&recording);
    sites.retain(|position, _| !skip.contains(position.as_str()));
    let again = args.iter().position(|arg| arg == "--again").map(|at| read(Path::new(&args[at + 1])));

    type Key = fn(&Function) -> u64;
    let keys: [(&str, Key); 2] =
        [("the exact text", |f| f.exact), ("the text with the names numbered", |f| f.renamed)];
    let all: HashSet<String> = sites.keys().cloned().collect();
    for (title, chosen) in [("all recorded sites", &all), ("the heavy sites", &heavy)] {
        let whole: usize =
            chosen.iter().filter_map(|p| sites.get(p)).flatten().map(|script| script.length).sum();
        println!("## {title}: {} sites, {:.1} million code units", chosen.len(), whole as f64 / 1e6);
        for (name, key) in keys {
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
