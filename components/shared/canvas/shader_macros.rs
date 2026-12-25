// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How long a shader is, and how much its macros can make at most (#1216,
//! `docs/design/process-broker/1216-shaders-translated-by-the-thread.md`).
//!
//! ANGLE limits how deep macros nest and how many tokens it holds at one time, but not how many
//! it makes in all, and a short source can ask for more than any computer can do. So the source
//! is looked at before ANGLE gets it. This does not expand anything: it computes a number that
//! is never lower than what ANGLE will do. Where that cannot be known, the source is refused.
//!
//! What it takes for granted, from ANGLE's `src/compiler/preprocessor`:
//!
//! * A macro is not expanded again inside its own expansion.
//! * The arguments of a call are collected as they are written, then each is expanded by itself,
//!   put in the place of its parameter, and read again with the rest of the body.
//! * A call can begin in one text and end in another one, or get its name from an argument.
//!   Nobody can say from the text alone what such a call repeats. That is the case that is
//!   refused, unless no call in the source repeats or expands anything.
//!
//! All branches of `#if` count, and of several definitions of a name the largest. A name with a
//! definition can also be without one where it is used.
//!
//! What is there when the macros are expanded has a limit too: for some long sources the time
//! that ANGLE takes grows with the square of their length. So has the source as it is written,
//! because ANGLE also reads what is no token.

use std::borrow::Cow;
use std::collections::HashMap;

/// The most for one use of a macro, with everything in its arguments, if there are macros with
/// arguments. With them ANGLE gives up at 10,000 tokens that it holds at one time, and then goes
/// on with half an expansion. Below this it never gets there. (Every token counts twice here:
/// ANGLE looks at some of them two times.)
const MOST_FOR_ONE_USE: u64 = 20_000;

/// The most for a whole source. The largest known one of a page needs less than a hundredth.
const MOST_FOR_A_SOURCE: u64 = 400_000;

/// The most tokens of a source, with those that its macros make. White space and comments are
/// none.
const MOST_TOKENS: u64 = 100_000;

/// The most bytes of a source, with white space and comments. The largest known valid one, of
/// a conformance test, has about a fifth.
const MOST_BYTES: usize = 1_000_000;

/// So deep can macros be made of other macros.
const DEEPEST: usize = 256;

/// The most parameters of a macro. ANGLE compares each one with all others.
const MOST_PARAMETERS: usize = 1_000;

/// The most tokens in definitions that are looked at, some more than once.
const MOST_LOOKED_AT: usize = 1_000_000;

/// ANGLE cuts longer names off here in WebGL 1, and at 1,024 in WebGL 2.
const LONG_NAME: usize = 256;

/// So deep does ANGLE nest calls in the arguments of calls.
const DEEPEST_CALL: u64 = 1_000;

/// What there is to do for a source at most.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacroWork {
    /// What the use of a macro that makes the most makes, in half tokens, or 0 if it does not
    /// matter.
    pub largest_use: u64,
    /// What all macros make, in half tokens.
    pub all: u64,
    /// The tokens of the source, and those that the macros leave there.
    pub tokens: u64,
}

impl MacroWork {
    /// `None` if there is no telling, or if the source is too long without its macros.
    pub fn of(source: &str) -> Option<MacroWork> {
        if source.len() > MOST_BYTES {
            return None;
        }
        let source = without_continued_lines(source);
        let mut macros = Macros::new();
        let mut texts = Vec::new();
        let mut text = Vec::new();
        let mut tokens = Tokens::new(&source);
        while let Some(token) = tokens.next() {
            match token {
                Token::Hash => {
                    // Which text follows a directive is not known, so none goes on after it.
                    texts.push(std::mem::take(&mut text));
                    let mut line: Vec<_> = tokens
                        .by_ref()
                        .take_while(|token| *token != Token::LineEnd)
                        .collect();
                    match line.first() {
                        Some(Token::Name("define")) => define(&mut macros, &line[1..])?,
                        Some(Token::Name("if" | "elif" | "line")) => {
                            // Here the end of the line is a token, and no name can go beyond it.
                            line.push(Token::Other);
                            texts.push(line);
                        },
                        _ => {},
                    }
                },
                Token::LineEnd => {},
                token => text.push(token),
            }
        }
        texts.push(text);
        if tokens.count > MOST_TOKENS {
            return None;
        }
        if tokens.has_like_names && !macros.is_empty() {
            return None;
        }

        let mut reader = Reader {
            macros: &macros,
            known: HashMap::new(),
            in_use: HashMap::new(),
            lowest_in_use: usize::MAX,
            looked_at: 0,
            largest_use: 0,
            is_unclear: false,
            is_too_much: false,
        };
        let mut all = 0_u64;
        let mut output = 0_u64;
        for text in &texts {
            let cost = reader.read(text, None);
            all = all.saturating_add(cost.work);
            output = output.saturating_add(cost.output);
        }
        if reader.is_too_much {
            return None;
        }
        let has_calls = macros.values().flatten().any(Macro::is_call);
        if !has_calls {
            reader.largest_use = 0;
        } else if reader.is_unclear {
            // If no call gives anything but plain tokens, it does not matter where it begins and
            // ends: every token is expanded once at most, and collected once for each call that
            // it is in.
            if !macros.values().flatten().all(|one| one.is_plain(&macros)) {
                return None;
            }
            let written: usize = texts.iter().map(Vec::len).sum();
            all = all.saturating_add(2 * written as u64);
            all = all.saturating_mul(all.min(DEEPEST_CALL));
            output = all;
            reader.largest_use = 0;
        }
        Some(MacroWork {
            largest_use: reader.largest_use,
            all,
            tokens: tokens.count.saturating_add(output / 2),
        })
    }

    pub fn is_too_much(&self) -> bool {
        self.largest_use > MOST_FOR_ONE_USE ||
            self.all > MOST_FOR_A_SOURCE ||
            self.tokens > MOST_TOKENS
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Token<'a> {
    Name(&'a str),
    Open {
        after_space: bool,
    },
    Close,
    Comma,
    /// The `#` that begins a directive.
    Hash,
    LineEnd,
    Other,
}

/// A `\` at the end of a line joins it with the next one, before anything else is read.
fn without_continued_lines(source: &str) -> Cow<'_, str> {
    if !source.contains('\\') {
        return source.into();
    }
    let mut joined = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find('\\') {
        joined.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        rest = if let Some(next) = after.strip_prefix("\r\n") {
            next
        } else if let Some(next) = after.strip_prefix(['\n', '\r']) {
            next
        } else {
            joined.push('\\');
            after
        };
    }
    joined.push_str(rest);
    joined.into()
}

/// It ends early if there are more than `MOST_TOKENS`.
struct Tokens<'a> {
    rest: &'a str,
    /// How many there were, without the ends of lines.
    count: u64,
    /// The bytes of a character that are still to come. ANGLE reads bytes, and each one that it
    /// does not know is a token.
    more_bytes: usize,
    is_at_line_start: bool,
    /// The long names, by the part that ANGLE keeps.
    long_names: HashMap<&'a str, &'a str>,
    /// There are two names that can be one for ANGLE.
    has_like_names: bool,
}

impl<'a> Tokens<'a> {
    fn new(rest: &'a str) -> Self {
        Tokens {
            rest,
            count: 0,
            more_bytes: 0,
            is_at_line_start: true,
            long_names: HashMap::new(),
            has_like_names: false,
        }
    }

    fn cut(&mut self, length: usize) -> &'a str {
        let (cut, rest) = self.rest.split_at(length);
        self.rest = rest;
        cut
    }

    /// Cut off what is at the start and made of bytes like this.
    fn cut_run(&mut self, is_like: impl Fn(u8) -> bool) -> &'a str {
        let end = self.rest.bytes().position(|byte| !is_like(byte));
        self.cut(end.unwrap_or(self.rest.len()))
    }

    /// Every letter behind a digit belongs to the number, whether it makes sense or not, and a
    /// sign only in an exponent.
    fn cut_number(&mut self) {
        let number = self.cut_run(|byte| byte.is_ascii_alphanumeric() || b"_.".contains(&byte));
        let Some(mantissa) = number.strip_suffix(['e', 'E']) else {
            return;
        };
        let points = mantissa.bytes().filter(|byte| *byte == b'.').count();
        let digits = mantissa.bytes().filter(u8::is_ascii_digit).count();
        if points > 1 || points + digits != mantissa.len() {
            return;
        }
        if let [b'+' | b'-', b'0'..=b'9', ..] = self.rest.as_bytes() {
            self.cut(1);
            self.cut_run(|byte| byte.is_ascii_digit());
            if self.rest.starts_with(['f', 'F']) {
                self.cut(1);
            }
        }
    }

    fn read(&mut self) -> Option<Token<'a>> {
        if self.more_bytes > 0 {
            self.more_bytes -= 1;
            return Some(Token::Other);
        }
        let mut after_space = false;
        loop {
            if self.rest.starts_with("//") {
                self.cut_run(|byte| byte != b'\r' && byte != b'\n');
            } else if self.rest.starts_with("/*") {
                // The end of a line in a comment is none.
                let end = self.rest[2..].find("*/")? + 4;
                self.cut(end);
                after_space = true;
            } else if !self
                .cut_run(|byte| b" \t\x0b\x0c".contains(&byte))
                .is_empty()
            {
                after_space = true;
            } else {
                break;
            }
        }
        let is_at_line_start = std::mem::take(&mut self.is_at_line_start);
        let first = self.rest.chars().next()?;
        let second = self.rest.as_bytes().get(1);
        if first.is_ascii_digit() || first == '.' && second.is_some_and(u8::is_ascii_digit) {
            self.cut_number();
            return Some(Token::Other);
        }
        if first.is_ascii_alphabetic() || first == '_' {
            let name = self.cut_run(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
            if name.len() >= LONG_NAME {
                let known = self.long_names.entry(&name[..LONG_NAME]).or_insert(name);
                self.has_like_names |= *known != name;
            }
            return Some(Token::Name(name));
        }
        self.cut(first.len_utf8());
        self.more_bytes = first.len_utf8() - 1;
        Some(match first {
            '(' => Token::Open { after_space },
            ')' => Token::Close,
            ',' => Token::Comma,
            '#' if is_at_line_start => Token::Hash,
            '\r' | '\n' => {
                if first == '\r' && self.rest.starts_with('\n') {
                    self.cut(1);
                }
                self.is_at_line_start = true;
                Token::LineEnd
            },
            _ => Token::Other,
        })
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        let token = self.read()?;
        self.count += u64::from(token != Token::LineEnd);
        (self.count <= MOST_TOKENS).then_some(token)
    }
}

/// One definition.
struct Macro<'a> {
    /// The place of each parameter, or `None` for a macro without parentheses.
    parameters: Option<HashMap<&'a str, usize>>,
    body: Vec<Token<'a>>,
}

/// All definitions of each name.
type Macros<'a> = HashMap<&'a str, Vec<Macro<'a>>>;

impl<'a> Macro<'a> {
    fn is_call(&self) -> bool {
        self.parameters.is_some()
    }

    fn parameter(&self, name: &str) -> Option<usize> {
        self.parameters.as_ref()?.get(name).copied()
    }

    /// Whether a call of this macro gives only tokens that nothing more can come of.
    fn is_plain(&self, macros: &Macros<'a>) -> bool {
        !self.is_call() ||
            self.body.iter().all(|token| match token {
                Token::Name(name) => self.parameter(name).is_none() && !macros.contains_key(name),
                _ => true,
            })
    }
}

/// `None` if the definition has too many parameters.
fn define<'a>(macros: &mut Macros<'a>, line: &[Token<'a>]) -> Option<()> {
    let Some((Token::Name(name), mut rest)) = line.split_first() else {
        return Some(());
    };
    let mut parameters = None;
    if let Some((Token::Open { after_space: false }, inside)) = rest.split_first() {
        let mut places = HashMap::new();
        rest = inside;
        while let Some((Token::Name(parameter), after)) = rest.split_first() {
            if places.len() == MOST_PARAMETERS {
                return None;
            }
            let place = places.len();
            places.entry(*parameter).or_insert(place);
            rest = after;
            match rest.split_first() {
                Some((Token::Comma, after)) => rest = after,
                _ => break,
            }
        }
        let Some((Token::Close, body)) = rest.split_first() else {
            // ANGLE does not take this definition.
            return Some(());
        };
        parameters = Some(places);
        rest = body;
    }
    macros.entry(*name).or_default().push(Macro {
        parameters,
        body: rest.to_vec(),
    });
    Some(())
}

/// What comes of a text at most. For the body of a macro there is a part for each token of the
/// arguments: what the parameter that is repeated most often makes of it.
#[derive(Clone, Copy, Default)]
struct Cost {
    /// How many tokens ANGLE looks at.
    work: u64,
    work_for_argument: u64,
    /// How many tokens are there at the end.
    output: u64,
    output_for_argument: u64,
}

impl Cost {
    fn max(self, other: Cost) -> Cost {
        Cost {
            work: self.work.max(other.work),
            work_for_argument: self.work_for_argument.max(other.work_for_argument),
            output: self.output.max(other.output),
            output_for_argument: self.output_for_argument.max(other.output_for_argument),
        }
    }
}

/// How often something counts at the place that is read.
#[derive(Clone, Copy)]
struct Weight {
    /// Once for each call around it that collects it.
    collected: u64,
    work: u64,
    output: u64,
}

impl Weight {
    fn of_token(self) -> u64 {
        self.collected
            .saturating_add(self.work)
            .saturating_add(self.output)
    }

    fn of_macro(self, cost: Cost) -> u64 {
        let work = self.work.saturating_mul(cost.work);
        work.saturating_add(self.output.saturating_mul(cost.output))
    }

    /// The weight in the arguments of a call. They are collected once more and expanded once.
    /// What comes of that is put into the body. If the macro is not defined there, or not
    /// expanded, they stay where they are.
    fn in_call(self, cost: Cost) -> Weight {
        let work = self.work.saturating_mul(cost.work_for_argument);
        let output = self.output.saturating_mul(cost.output_for_argument);
        Weight {
            collected: self.collected.saturating_add(self.work),
            work: self.work,
            output: work.saturating_add(output).max(self.output),
        }
    }
}

/// For the work and for the output of a text, which are counted at the same time.
type Both<T> = [T; 2];

struct Group {
    is_call: bool,
    weight_outside: Both<Weight>,
}

struct Reader<'m, 'a> {
    macros: &'m Macros<'a>,
    known: HashMap<&'a str, Cost>,
    /// The macros whose bodies are being read, and how deep each one is.
    in_use: HashMap<&'a str, usize>,
    /// The least deep one of them that was met since a body was begun.
    lowest_in_use: usize,
    looked_at: usize,
    largest_use: u64,
    /// There is a call that does not begin and end in one text.
    is_unclear: bool,
    is_too_much: bool,
}

impl<'m, 'a> Reader<'m, 'a> {
    fn cost(&mut self, name: &'a str, definitions: &'m [Macro<'a>]) -> Cost {
        if let Some(cost) = self.known.get(name) {
            return *cost;
        }
        let depth = self.in_use.len();
        if depth == DEEPEST {
            self.is_too_much = true;
            return Cost::default();
        }
        self.in_use.insert(name, depth);
        let lowest_before = std::mem::replace(&mut self.lowest_in_use, usize::MAX);
        let mut cost = Cost::default();
        for definition in definitions {
            self.looked_at += definition.body.len();
            cost = cost.max(self.read(&definition.body, Some(definition)));
        }
        self.in_use.remove(name);
        if self.lowest_in_use >= depth {
            // Nothing was left out because of where this macro is used.
            self.known.insert(name, cost);
            self.lowest_in_use = lowest_before;
        } else {
            self.lowest_in_use = self.lowest_in_use.min(lowest_before);
        }
        cost
    }

    /// `inside` is the macro whose body the text is. In the text of the source itself only what
    /// macros make counts.
    fn read(&mut self, text: &[Token<'a>], inside: Option<&Macro<'a>>) -> Cost {
        let macros = self.macros;
        let parameters = inside.and_then(|one| one.parameters.as_ref());
        let mut for_argument = vec![[0_u64; 2]; parameters.map_or(0, HashMap::len)];
        let mut sum: Both<u64> = [0; 2];
        let mut weight: Both<Weight> = [(1, 0), (0, 1)].map(|(work, output)| Weight {
            collected: 0,
            work,
            output,
        });
        let mut groups: Vec<Group> = Vec::new();
        let mut calls = 0;
        // The weight in the call that begins with the next token.
        let mut call: Option<Both<Weight>> = None;
        let mut before_use = 0;
        for (index, token) in text.iter().enumerate() {
            self.is_too_much |= self.looked_at > MOST_LOOKED_AT;
            if self.is_too_much {
                return Cost::default();
            }
            let is_in_use = calls > 0 || call.is_some();
            if inside.is_none() && !is_in_use {
                self.largest_use = self.largest_use.max(sum[0] - before_use);
                before_use = sum[0];
            }
            let definitions = match token {
                Token::Name(name) => macros.get(name),
                _ => None,
            };
            if inside.is_some() || is_in_use || definitions.is_some() {
                for (sum, weight) in sum.iter_mut().zip(weight) {
                    *sum = sum.saturating_add(weight.of_token().saturating_mul(2));
                }
            }
            match token {
                Token::Open { .. } => {
                    groups.push(Group {
                        is_call: call.is_some(),
                        weight_outside: weight,
                    });
                    if let Some(in_call) = call.take() {
                        weight = in_call;
                        calls += 1;
                    }
                },
                Token::Close => match groups.pop() {
                    Some(group) => {
                        weight = group.weight_outside;
                        calls -= usize::from(group.is_call);
                    },
                    None => self.is_unclear |= inside.is_some(),
                },
                Token::Name(name) => {
                    if let Some(place) = inside.and_then(|one| one.parameter(name)) {
                        for (sum, weight) in for_argument[place].iter_mut().zip(weight) {
                            *sum = sum.saturating_add(weight.of_token());
                        }
                        continue;
                    }
                    let Some(definitions) = definitions else {
                        continue;
                    };
                    if let Some(depth) = self.in_use.get(name) {
                        self.lowest_in_use = self.lowest_in_use.min(*depth);
                        continue;
                    }
                    let cost = self.cost(name, definitions);
                    for (sum, weight) in sum.iter_mut().zip(weight) {
                        *sum = sum.saturating_add(weight.of_macro(cost));
                    }
                    if !definitions.iter().any(Macro::is_call) {
                        continue;
                    }
                    // A name without its parentheses is no call. But some other text may come to
                    // stand behind it: that behind the end of this text or of an argument, or
                    // what a macro or a parameter gives.
                    let can_be_moved = inside.is_some() || calls > 0;
                    match text.get(index + 1) {
                        Some(Token::Open { .. }) => {
                            call = Some(weight.map(|weight| weight.in_call(cost)));
                        },
                        None => self.is_unclear = true,
                        Some(Token::Comma | Token::Close) => {
                            self.is_unclear |=
                                can_be_moved && groups.last().is_none_or(|group| group.is_call);
                        },
                        Some(Token::Name(next)) => {
                            let is_parameter =
                                inside.is_some_and(|one| one.parameter(next).is_some());
                            self.is_unclear |=
                                can_be_moved && (is_parameter || macros.contains_key(next));
                        },
                        Some(_) => {},
                    }
                },
                _ => {},
            }
        }
        if inside.is_none() {
            self.largest_use = self.largest_use.max(sum[0] - before_use);
        }
        self.is_unclear |= calls > 0 || inside.is_some() && !groups.is_empty();
        let most = |which: usize| for_argument.iter().map(|one| one[which]).max();
        Cost {
            work: sum[0],
            work_for_argument: most(0).unwrap_or(0),
            output: sum[1],
            output_for_argument: most(1).unwrap_or(0),
        }
    }
}
