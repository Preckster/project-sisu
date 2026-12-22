// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Checks the syntax of a script without making a tree (step 3 of `boa-speed.md`).
//!
//! An experiment: what does it cost to know that a function which nobody calls has no early error, and
//! which names it holds? It is the whole grammar of a script, with these early errors: assignment targets
//! and patterns, names declared twice, labels, `break` and `continue`, `return`, what strict mode forbids,
//! `yield` and `await`, `super`, `new.target`, private names, constructors. It leaves out the pattern of a
//! regular expression, `import` and `export`, and whether a letter outside ASCII may stand in a name.

/// A syntax error. Where it is, the checker knows.
type R<T = ()> = Option<T>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tok {
    Eof,
    Bad,
    Name,
    Private,
    Number,
    Text,
    Tick,
    BraceOpen,
    BraceClose,
    ParenOpen,
    ParenClose,
    BracketOpen,
    BracketClose,
    Dot,
    Dots,
    Semicolon,
    Comma,
    Colon,
    Question,
    OptionalDot,
    Arrow,
    Assign,
    OperatorAssign,
    LogicalAssign,
    PlusMinus,
    Step,
    Not,
    Star,
    Slash,
    SlashAssign,
    Power,
    Nullish,
    /// Any other operator between two values, with its precedence.
    Binary(u8),
}

/// The words that the grammar knows. Up to `With` they are never names.
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
#[rustfmt::skip]
enum Word {
    Break, Case, Catch, Class, Const, Continue, Debugger, Default, Delete, Do, Else, Enum, Export, Extends,
    False, Finally, For, Function, If, Import, In, Instanceof, New, Null, Return, Super, Switch, This, Throw,
    True, Try, Typeof, Var, Void, While, With,
    // Not names in strict mode.
    Reserved, Let, Static, Yield,
    // Names, but not to be bound in strict mode.
    Eval, Arguments,
    Await, Async, Of, Get, Set, Constructor, Proto, Plain,
}

fn word(text: &[u8]) -> Word {
    if !(2..=11).contains(&text.len()) || !(text[0].is_ascii_lowercase() || text[0] == b'_') {
        return Word::Plain;
    }
    match text {
        b"break" => Word::Break,
        b"case" => Word::Case,
        b"catch" => Word::Catch,
        b"class" => Word::Class,
        b"const" => Word::Const,
        b"continue" => Word::Continue,
        b"debugger" => Word::Debugger,
        b"default" => Word::Default,
        b"delete" => Word::Delete,
        b"do" => Word::Do,
        b"else" => Word::Else,
        b"enum" => Word::Enum,
        b"export" => Word::Export,
        b"extends" => Word::Extends,
        b"false" => Word::False,
        b"finally" => Word::Finally,
        b"for" => Word::For,
        b"function" => Word::Function,
        b"if" => Word::If,
        b"import" => Word::Import,
        b"in" => Word::In,
        b"instanceof" => Word::Instanceof,
        b"new" => Word::New,
        b"null" => Word::Null,
        b"return" => Word::Return,
        b"super" => Word::Super,
        b"switch" => Word::Switch,
        b"this" => Word::This,
        b"throw" => Word::Throw,
        b"true" => Word::True,
        b"try" => Word::Try,
        b"typeof" => Word::Typeof,
        b"var" => Word::Var,
        b"void" => Word::Void,
        b"while" => Word::While,
        b"with" => Word::With,
        b"implements" | b"interface" | b"package" | b"private" | b"protected" | b"public" => {
            Word::Reserved
        },
        b"let" => Word::Let,
        b"static" => Word::Static,
        b"yield" => Word::Yield,
        b"eval" => Word::Eval,
        b"arguments" => Word::Arguments,
        b"await" => Word::Await,
        b"async" => Word::Async,
        b"of" => Word::Of,
        b"get" => Word::Get,
        b"set" => Word::Set,
        b"constructor" => Word::Constructor,
        b"__proto__" => Word::Proto,
        _ => Word::Plain,
    }
}

#[derive(Clone, Copy)]
struct Token {
    tok: Tok,
    start: usize,
    end: usize,
    /// A line ended before it.
    line: bool,
    /// A name with an escape, or a string or number that strict mode forbids.
    odd: bool,
    word: Word,
    /// The number of the name.
    id: u32,
}

// What an expression can still become.
type E = u16;
const OTHER: E = 0;
/// It can stand left of `=`.
const TARGET: E = 1;
/// `x = y`, which in a pattern is a target with a default.
const DEFAULT: E = 2;
/// It holds `{ a = 1 }`, which only a pattern may.
const INIT: E = 4;
/// It can stand beside `++` and `+=`.
const SIMPLE: E = 8;
const NAME: E = 16;
/// An arrow function, which cannot be the side of an operator.
const ARROW: E = 32;
const UNARY: E = 64;
const LOGIC: E = 128;
const NULLISH: E = 256;
/// The word `async` alone.
const ASYNC: E = 512;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lexical,
    Var,
    Parameter,
    Catch,
    Function,
    BlockFunction,
}

#[derive(Clone, Copy)]
struct Declared {
    id: u32,
    kind: Kind,
    scope: u32,
    /// The declaration of the same name that this one hides.
    before: u32,
}

const NONE: u32 = u32::MAX;

/// What a function changes for the code in it.
#[derive(Clone, Copy)]
struct Context {
    strict: bool,
    function: bool,
    generator: bool,
    asynchronous: bool,
    parameters: bool,
    super_property: bool,
    super_call: bool,
    new_target: bool,
    /// In the value of a class field or in a static block, where `arguments` is an error.
    field: bool,
    static_block: bool,
    loops: u32,
    breaks: u32,
    labels: usize,
    number: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Plain,
    Arrow,
    Method,
    Constructor,
    DerivedConstructor,
    Getter,
    Setter,
}

/// The name of a property.
#[derive(Clone, Copy)]
struct Property {
    token: Token,
    computed: bool,
}

pub struct Checker<'a> {
    text: &'a [u8],
    at: usize,
    t: Token,
    context: Context,
    functions: u32,
    /// Where an arrow function may start.
    arrow_at: usize,
    // The names: an open table of numbers, and for each number its hash and its place in the text.
    table: Vec<u32>,
    names: Vec<(u32, u32, u32)>,
    escaped: Vec<Box<[u8]>>,
    /// For each name its last declaration.
    last: Vec<u32>,
    /// For each name the last function that was seen to use it.
    used_in: Vec<u32>,
    declared: Vec<Declared>,
    scope: u32,
    hoisted: Vec<u32>,
    labels: Vec<(u32, bool)>,
    /// A binding that strict mode forbids was seen in the head of this function.
    not_strict: bool,
    twice: bool,
    private_declared: Vec<(u32, u8)>,
    private_used: Vec<u32>,
    classes: u32,
    /// The names that functions hold, one entry for each function and name.
    pub uses: usize,
    /// Where each token starts, when it is asked for.
    pub starts: Option<Vec<usize>>,
}

fn is_part(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

impl<'a> Checker<'a> {
    pub fn new(text: &'a [u8]) -> Self {
        let nothing = Token {
            tok: Tok::Eof,
            start: 0,
            end: 0,
            line: true,
            odd: false,
            word: Word::Plain,
            id: 0,
        };
        let context = Context {
            strict: false,
            function: false,
            generator: false,
            asynchronous: false,
            parameters: false,
            super_property: false,
            super_call: false,
            new_target: false,
            field: false,
            static_block: false,
            loops: 0,
            breaks: 0,
            labels: 0,
            number: 0,
        };
        Self {
            text,
            at: 0,
            t: nothing,
            context,
            functions: 0,
            arrow_at: usize::MAX,
            table: vec![NONE; 1024],
            names: Vec::new(),
            escaped: Vec::new(),
            last: Vec::new(),
            used_in: Vec::new(),
            declared: Vec::new(),
            scope: 0,
            hoisted: Vec::new(),
            labels: Vec::new(),
            not_strict: false,
            twice: false,
            private_declared: Vec::new(),
            private_used: Vec::new(),
            classes: 0,
            uses: 0,
            starts: None,
        }
    }

    /// Whether the text is a script; if not, where the error was seen.
    pub fn script(&mut self) -> Result<(), usize> {
        if self.text.starts_with(b"#!") {
            self.line_comment();
        }
        self.next();
        self.whole().ok_or(self.t.start)
    }

    fn whole(&mut self) -> R {
        self.directives(true)?;
        while self.t.tok != Tok::Eof {
            self.item(true)?;
        }
        Some(())
    }

    // The lexer.

    fn byte(&self, at: usize) -> u8 {
        self.text.get(at).copied().unwrap_or(0)
    }

    fn line_comment(&mut self) {
        while let Some(&byte) = self.text.get(self.at) {
            if matches!(byte, b'\n' | b'\r') || (byte == 0xE2 && self.separator(self.at)) {
                return;
            }
            self.at += 1;
        }
    }

    /// U+2028 or U+2029, which end a line.
    fn separator(&self, at: usize) -> bool {
        self.text[at..].starts_with(b"\xE2\x80\xA8") || self.text[at..].starts_with(b"\xE2\x80\xA9")
    }

    fn character(&self, at: usize) -> Option<char> {
        let end = (at + 4).min(self.text.len());
        self.text[at..end]
            .utf8_chunks()
            .next()?
            .valid()
            .chars()
            .next()
    }

    fn next(&mut self) {
        self.t.line = false;
        self.t.odd = false;
        loop {
            let byte = self.byte(self.at);
            match byte {
                b' ' | b'\t' | 0x0B | 0x0C => self.at += 1,
                b'\n' | b'\r' => {
                    self.at += 1;
                    self.t.line = true;
                },
                b'/' if self.byte(self.at + 1) == b'/' => self.line_comment(),
                b'/' if self.byte(self.at + 1) == b'*' => {
                    let mut at = self.at + 2;
                    loop {
                        match self.text.get(at) {
                            None => return self.bad(),
                            Some(b'*') if self.byte(at + 1) == b'/' => break,
                            Some(b'\n' | b'\r') => self.t.line = true,
                            Some(0xE2) if self.separator(at) => self.t.line = true,
                            _ => {},
                        }
                        at += 1;
                    }
                    self.at = at + 2;
                },
                b'<' if self.text[self.at..].starts_with(b"<!--") => self.line_comment(),
                b'-' if (self.t.line || self.t.end == 0)
                    && self.text[self.at..].starts_with(b"-->") =>
                {
                    self.line_comment();
                },
                0x80.. => match self.character(self.at) {
                    Some('\u{2028}' | '\u{2029}') => {
                        self.at += 3;
                        self.t.line = true;
                    },
                    Some(c) if c == '\u{FEFF}' || (c.is_whitespace() && c != '\u{85}') => {
                        self.at += c.len_utf8()
                    },
                    _ => break,
                },
                _ => break,
            }
        }
        self.t.start = self.at;
        if let Some(starts) = &mut self.starts {
            starts.push(self.at);
        }
        let Some(&byte) = self.text.get(self.at) else {
            self.t.tok = Tok::Eof;
            self.t.end = self.at;
            return;
        };
        self.at += 1;
        let one = self.byte(self.at);
        let two = self.byte(self.at + 1);
        let (tok, more) = match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$' | b'\\' | 0x80.. => {
                return self.name(Tok::Name);
            },
            b'#' => {
                self.t.start += 1;
                if !(is_part(one) || one == b'\\' || one >= 0x80) || one.is_ascii_digit() {
                    return self.bad();
                }
                self.at += 1;
                return self.name(Tok::Private);
            },
            b'0'..=b'9' => return self.number(),
            b'.' if one.is_ascii_digit() => return self.number(),
            b'"' | b'\'' => return self.string(byte),
            b'`' => (Tok::Tick, 0),
            b'{' => (Tok::BraceOpen, 0),
            b'}' => (Tok::BraceClose, 0),
            b'(' => (Tok::ParenOpen, 0),
            b')' => (Tok::ParenClose, 0),
            b'[' => (Tok::BracketOpen, 0),
            b']' => (Tok::BracketClose, 0),
            b'.' if one == b'.' && two == b'.' => (Tok::Dots, 2),
            b'.' => (Tok::Dot, 0),
            b';' => (Tok::Semicolon, 0),
            b',' => (Tok::Comma, 0),
            b':' => (Tok::Colon, 0),
            b'~' => (Tok::Not, 0),
            b'?' => match (one, two) {
                (b'?', b'=') => (Tok::LogicalAssign, 2),
                (b'?', _) => (Tok::Nullish, 1),
                (b'.', two) if !two.is_ascii_digit() => (Tok::OptionalDot, 1),
                _ => (Tok::Question, 0),
            },
            b'=' => match (one, two) {
                (b'=', b'=') => (Tok::Binary(6), 2),
                (b'=', _) => (Tok::Binary(6), 1),
                (b'>', _) => (Tok::Arrow, 1),
                _ => (Tok::Assign, 0),
            },
            b'!' => match (one, two) {
                (b'=', b'=') => (Tok::Binary(6), 2),
                (b'=', _) => (Tok::Binary(6), 1),
                _ => (Tok::Not, 0),
            },
            b'+' | b'-' if one == byte => (Tok::Step, 1),
            b'+' | b'-' if one == b'=' => (Tok::OperatorAssign, 1),
            b'+' | b'-' => (Tok::PlusMinus, 0),
            b'*' => match (one, two) {
                (b'*', b'=') => (Tok::OperatorAssign, 2),
                (b'*', _) => (Tok::Power, 1),
                (b'=', _) => (Tok::OperatorAssign, 1),
                _ => (Tok::Star, 0),
            },
            b'/' if one == b'=' => (Tok::SlashAssign, 1),
            b'/' => (Tok::Slash, 0),
            b'%' | b'^' if one == b'=' => (Tok::OperatorAssign, 1),
            b'%' => (Tok::Binary(10), 0),
            b'^' => (Tok::Binary(4), 0),
            b'&' | b'|' => match (one == byte, two) {
                (true, b'=') => (Tok::LogicalAssign, 2),
                (true, _) => (Tok::Binary(if byte == b'&' { 2 } else { 1 }), 1),
                _ if one == b'=' => (Tok::OperatorAssign, 1),
                _ => (Tok::Binary(if byte == b'&' { 5 } else { 3 }), 0),
            },
            b'<' => match (one, two) {
                (b'<', b'=') => (Tok::OperatorAssign, 2),
                (b'<', _) => (Tok::Binary(8), 1),
                (b'=', _) => (Tok::Binary(7), 1),
                _ => (Tok::Binary(7), 0),
            },
            b'>' => {
                let signs = 1 + usize::from(one == b'>') + usize::from(one == b'>' && two == b'>');
                let equal = self.byte(self.at + signs - 1) == b'=';
                match (signs, equal) {
                    (1, equal) => (Tok::Binary(7), usize::from(equal)),
                    (_, true) => (Tok::OperatorAssign, signs),
                    (_, false) => (Tok::Binary(8), signs - 1),
                }
            },
            _ => (Tok::Bad, 0),
        };
        self.at += more;
        self.t.tok = tok;
        self.t.end = self.at;
    }

    fn bad(&mut self) {
        self.t.tok = Tok::Bad;
        self.t.start = self.at;
        self.t.end = self.at;
    }

    fn name(&mut self, tok: Tok) {
        let start = self.t.start;
        let mut at = start;
        let mut hash = 0x811C_9DC5_u32;
        while let Some(&byte) = self.text.get(at) {
            if !is_part(byte) {
                if byte == b'\\' {
                    return self.escaped_name(tok);
                }
                if byte < 0x80 {
                    break;
                }
                let Some(c) = self.character(at) else {
                    self.at = at;
                    return self.bad();
                };
                if c.is_whitespace() || matches!(c, '\u{FEFF}' | '\u{2028}' | '\u{2029}') {
                    break;
                }
                // The letters outside ASCII are hashed by their first byte only.
                at += c.len_utf8() - 1;
            }
            hash = (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193);
            at += 1;
        }
        self.at = at;
        if at == start {
            return self.bad();
        }
        self.t.end = at;
        self.t.tok = tok;
        self.t.word = word(&self.text[start..at]);
        self.t.id = self.intern(hash, start as u32, (at - start) as u32);
    }

    fn name_text(&self, (_, start, length): (u32, u32, u32)) -> &[u8] {
        if length == NONE {
            &self.escaped[start as usize]
        } else {
            &self.text[start as usize..(start + length) as usize]
        }
    }

    fn intern(&mut self, hash: u32, start: u32, length: u32) -> u32 {
        let new = (hash, start, length);
        let mask = self.table.len() - 1;
        let mut slot = (hash ^ (hash >> 15)) as usize & mask;
        while self.table[slot] != NONE {
            let id = self.table[slot];
            let known = self.names[id as usize];
            if known.0 == hash && self.name_text(known) == self.name_text(new) {
                return id;
            }
            slot = (slot + 1) & mask;
        }
        let id = self.names.len() as u32;
        self.table[slot] = id;
        self.names.push(new);
        self.last.push(NONE);
        self.used_in.push(NONE);
        if self.names.len() * 2 > self.table.len() {
            let mask = self.table.len() * 2 - 1;
            self.table = vec![NONE; mask + 1];
            for (id, (hash, ..)) in self.names.iter().enumerate() {
                let mut slot = (hash ^ (hash >> 15)) as usize & mask;
                while self.table[slot] != NONE {
                    slot = (slot + 1) & mask;
                }
                self.table[slot] = id as u32;
            }
        }
        id
    }

    fn escaped_name(&mut self, tok: Tok) {
        let mut plain = Vec::new();
        let mut at = self.t.start;
        while let Some(c) = self.character(at) {
            let c = if c == '\\' {
                self.at = at + 1;
                let Some(c) = self.unicode_escape().and_then(char::from_u32) else {
                    return self.bad();
                };
                if !(c.is_alphanumeric() || matches!(c, '$' | '_' | '\u{200C}' | '\u{200D}'))
                    || (plain.is_empty() && c.is_numeric())
                {
                    return self.bad();
                }
                at = self.at;
                c
            } else if is_part(c as u8) && c.is_ascii() || (!c.is_ascii() && !c.is_whitespace()) {
                at += c.len_utf8();
                c
            } else {
                break;
            };
            plain.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
        self.at = at;
        self.t.end = at;
        self.t.tok = tok;
        self.t.odd = true;
        self.t.word = word(&plain);
        let mut hash = 0x811C_9DC5_u32;
        for c in String::from_utf8_lossy(&plain).chars() {
            hash = (hash ^ u32::from(c.encode_utf8(&mut [0; 4]).as_bytes()[0]))
                .wrapping_mul(0x0100_0193);
        }
        self.escaped.push(plain.into());
        self.t.id = self.intern(hash, self.escaped.len() as u32 - 1, NONE);
    }

    /// `u0041` or `u{41}`, after the backslash.
    fn unicode_escape(&mut self) -> Option<u32> {
        if self.byte(self.at) != b'u' {
            return None;
        }
        self.at += 1;
        let mut value = 0;
        if self.byte(self.at) == b'{' {
            self.at += 1;
            let start = self.at;
            while self.byte(self.at) != b'}' {
                value = value * 16 + char::from(self.byte(self.at)).to_digit(16)?;
                if value > 0x10_FFFF {
                    return None;
                }
                self.at += 1;
            }
            self.at += 1;
            return (self.at > start + 1).then_some(value);
        }
        for _ in 0..4 {
            value = value * 16 + char::from(self.byte(self.at)).to_digit(16)?;
            self.at += 1;
        }
        Some(value)
    }

    fn digits(&mut self, allowed: impl Fn(u8) -> bool) -> bool {
        let start = self.at;
        loop {
            let byte = self.byte(self.at);
            if byte == b'_' {
                // Only between two digits.
                if self.at == start
                    || self.byte(self.at - 1) == b'_'
                    || !allowed(self.byte(self.at + 1))
                {
                    return false;
                }
            } else if !allowed(byte) {
                return self.at > start;
            }
            self.at += 1;
        }
    }

    fn number(&mut self) {
        let start = self.t.start;
        self.at = start;
        let first = self.byte(start);
        let mut good = true;
        match (first, self.byte(start + 1)) {
            (b'0', kind @ (b'x' | b'X' | b'o' | b'O' | b'b' | b'B')) => {
                self.at += 2;
                good = match kind {
                    b'x' | b'X' => self.digits(|byte| byte.is_ascii_hexdigit()),
                    b'o' | b'O' => self.digits(|byte| matches!(byte, b'0'..=b'7')),
                    _ => self.digits(|byte| matches!(byte, b'0' | b'1')),
                };
                self.at += usize::from(self.byte(self.at) == b'n');
            },
            (b'0', b'0'..=b'9') => {
                self.t.odd = true;
                let mut octal = true;
                while self.byte(self.at).is_ascii_digit() {
                    octal &= self.byte(self.at) < b'8';
                    self.at += 1;
                }
                if !octal {
                    self.fraction(&mut good);
                }
            },
            _ => {
                if first != b'.' {
                    good = self.digits(|byte| byte.is_ascii_digit());
                    good &= !(first == b'0' && self.byte(start + 1) == b'_');
                }
                if first != b'.' && self.byte(self.at) == b'n' {
                    self.at += 1;
                } else {
                    self.fraction(&mut good);
                }
            },
        }
        let after = self.byte(self.at);
        if !good || is_part(after) || after == b'\\' {
            return self.bad();
        }
        self.t.tok = Tok::Number;
        self.t.end = self.at;
    }

    fn fraction(&mut self, good: &mut bool) {
        if self.byte(self.at) == b'.' {
            self.at += 1;
            if self.byte(self.at).is_ascii_digit() {
                *good &= self.digits(|byte| byte.is_ascii_digit());
            }
        }
        if matches!(self.byte(self.at), b'e' | b'E') {
            self.at += 1;
            self.at += usize::from(matches!(self.byte(self.at), b'+' | b'-'));
            *good &= self.digits(|byte| byte.is_ascii_digit());
        }
    }

    fn string(&mut self, quote: u8) {
        loop {
            match self.text.get(self.at) {
                None | Some(b'\n' | b'\r') => return self.bad(),
                Some(b'\\') => {
                    self.at += 1;
                    match self.escape() {
                        Some(octal) => self.t.odd |= octal,
                        None => return self.bad(),
                    }
                },
                Some(&byte) => {
                    self.at += 1;
                    if byte == quote {
                        break;
                    }
                },
            }
        }
        self.t.tok = Tok::Text;
        self.t.end = self.at;
    }

    /// After a backslash in a string or a template. Gives whether strict mode forbids it.
    fn escape(&mut self) -> Option<bool> {
        match self.byte(self.at) {
            b'u' => {
                self.unicode_escape()?;
                return Some(false);
            },
            b'x' => {
                if !self.byte(self.at + 1).is_ascii_hexdigit()
                    || !self.byte(self.at + 2).is_ascii_hexdigit()
                {
                    return None;
                }
                self.at += 3;
                return Some(false);
            },
            b'0' if !self.byte(self.at + 1).is_ascii_digit() => {},
            b'0'..=b'9' => {
                self.at += 1;
                return Some(true);
            },
            b'\r' if self.byte(self.at + 1) == b'\n' => self.at += 1,
            _ => {},
        }
        if self.at >= self.text.len() {
            return None;
        }
        self.at += 1;
        Some(false)
    }

    /// The token before was the `` ` ``. Ends on the token after the template.
    fn template(&mut self, tagged: bool) -> R {
        loop {
            match *self.text.get(self.at)? {
                b'`' => {
                    self.at += 1;
                    self.next();
                    return Some(());
                },
                b'\\' => {
                    self.at += 1;
                    let start = self.at;
                    let forbidden = self.escape().unwrap_or(true);
                    if forbidden {
                        if !tagged {
                            return None;
                        }
                        self.at = start + 1;
                    }
                },
                b'$' if self.byte(self.at + 1) == b'{' => {
                    self.at += 2;
                    self.next();
                    self.expression(false)?;
                    if self.t.tok != Tok::BraceClose {
                        return None;
                    }
                },
                _ => self.at += 1,
            }
        }
    }

    /// The token is `/` or `/=`, where a value has to stand.
    fn regexp(&mut self) -> R {
        self.at = self.t.start + 1;
        let mut class = false;
        loop {
            match *self.text.get(self.at)? {
                b'\n' | b'\r' => return None,
                b'\\' => {
                    self.at += 1;
                    if matches!(self.byte(self.at), b'\n' | b'\r') {
                        return None;
                    }
                },
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => break,
                _ => {},
            }
            self.at += 1;
        }
        self.at += 1;
        let mut flags = 0_u32;
        while is_part(self.byte(self.at)) {
            let byte = self.byte(self.at);
            let flag = b"dgimsuvy".iter().position(|known| *known == byte)?;
            if flags & (1 << flag) != 0 {
                return None;
            }
            flags |= 1 << flag;
            self.at += 1;
        }
        // Not `u` and `v` together.
        if flags & 0b110_0000 == 0b110_0000 || self.byte(self.at) == b'\\' {
            return None;
        }
        self.next();
        Some(())
    }

    // Small help for the parser.

    fn eat(&mut self, tok: Tok) -> bool {
        let found = self.t.tok == tok;
        if found {
            self.next();
        }
        found
    }

    fn expect(&mut self, tok: Tok) -> R {
        self.eat(tok).then_some(())
    }

    fn is(&self, word: Word) -> bool {
        self.t.tok == Tok::Name && self.t.word == word && !self.t.odd
    }

    fn eat_word(&mut self, word: Word) -> bool {
        let found = self.is(word);
        if found {
            self.next();
        }
        found
    }

    fn peek(&mut self) -> Token {
        let (t, at) = (self.t, self.at);
        self.next();
        let found = self.t;
        (self.t, self.at) = (t, at);
        found
    }

    fn semicolon(&mut self) -> R {
        if self.eat(Tok::Semicolon)
            || self.t.line
            || matches!(self.t.tok, Tok::BraceClose | Tok::Eof)
        {
            return Some(());
        }
        None
    }

    /// Whether the token is a name that can stand for a variable here.
    fn is_identifier(&self) -> bool {
        self.t.tok == Tok::Name
            && match self.t.word {
                word if word <= Word::With => false,
                Word::Yield => !self.context.strict && !self.context.generator,
                Word::Reserved | Word::Let | Word::Static => !self.context.strict,
                Word::Await => !self.context.asynchronous && !self.context.static_block,
                Word::Arguments => !self.context.field,
                _ => true,
            }
    }

    fn used(&mut self, id: u32) {
        let used = &mut self.used_in[id as usize];
        if *used != self.context.number {
            *used = self.context.number;
            self.uses += 1;
        }
    }

    // Scopes.

    fn open(&mut self) -> usize {
        self.scope += 1;
        self.declared.len()
    }

    fn declare(&mut self, id: u32, kind: Kind) -> R {
        let before = self.last[id as usize];
        if before != NONE {
            let old = self.declared[before as usize];
            if old.scope == self.scope {
                let clash = match kind {
                    Kind::Lexical => true,
                    Kind::Var => matches!(old.kind, Kind::Lexical | Kind::BlockFunction),
                    Kind::Function => old.kind == Kind::Lexical,
                    Kind::BlockFunction => old.kind != Kind::BlockFunction || self.context.strict,
                    Kind::Parameter | Kind::Catch => {
                        self.twice = true;
                        kind == Kind::Catch
                    },
                };
                if clash {
                    return None;
                }
                if old.kind == kind {
                    return Some(());
                }
            }
        }
        self.last[id as usize] = self.declared.len() as u32;
        self.declared.push(Declared {
            id,
            kind,
            scope: self.scope,
            before,
        });
        Some(())
    }

    /// Ends a scope. The `var`s of a block belong to the scope around it too.
    fn close(&mut self, from: usize, block: bool) -> R {
        self.hoisted.clear();
        while self.declared.len() > from {
            let Some(old) = self.declared.pop() else {
                break;
            };
            self.last[old.id as usize] = old.before;
            if block && old.kind == Kind::Var {
                self.hoisted.push(old.id);
            }
        }
        self.scope -= 1;
        while let Some(id) = self.hoisted.pop() {
            self.declare(id, Kind::Var)?;
        }
        Some(())
    }

    /// A name that is declared here.
    fn binding_name(&mut self, kind: Kind) -> R {
        if !self.is_identifier() || (kind == Kind::Lexical && self.t.word == Word::Let) {
            return None;
        }
        self.bound(self.t.word)?;
        self.used(self.t.id);
        self.declare(self.t.id, kind)?;
        self.next();
        Some(())
    }

    /// What strict mode has against binding this word.
    fn bound(&mut self, word: Word) -> R {
        if (Word::Reserved..=Word::Arguments).contains(&word) {
            if self.context.strict {
                return None;
            }
            self.not_strict = true;
        }
        Some(())
    }

    fn binding(&mut self, kind: Kind) -> R {
        match self.t.tok {
            Tok::BracketOpen => {
                self.next();
                while self.t.tok != Tok::BracketClose {
                    if self.eat(Tok::Comma) {
                        continue;
                    }
                    if self.eat(Tok::Dots) {
                        self.binding(kind)?;
                        break;
                    }
                    self.binding_with_default(kind)?;
                    if self.t.tok != Tok::BracketClose {
                        self.expect(Tok::Comma)?;
                    }
                }
                self.expect(Tok::BracketClose)
            },
            Tok::BraceOpen => {
                self.next();
                while self.t.tok != Tok::BraceClose {
                    if self.eat(Tok::Dots) {
                        self.binding_name(kind)?;
                        break;
                    }
                    if self.t.tok == Tok::Name && self.peek().tok != Tok::Colon {
                        self.binding_name(kind)?;
                        if self.eat(Tok::Assign) {
                            self.value(false)?;
                        }
                    } else {
                        self.property_name(false)?;
                        self.expect(Tok::Colon)?;
                        self.binding_with_default(kind)?;
                    }
                    if self.t.tok != Tok::BraceClose {
                        self.expect(Tok::Comma)?;
                    }
                }
                self.expect(Tok::BraceClose)
            },
            _ => self.binding_name(kind),
        }
    }

    fn binding_with_default(&mut self, kind: Kind) -> R {
        self.binding(kind)?;
        if self.eat(Tok::Assign) {
            self.value(false)?;
        }
        Some(())
    }

    // Statements.

    /// The strings at the start of a script or a function. Gives whether one of them is `use strict`.
    fn directives(&mut self, simple: bool) -> R {
        let mut odd = false;
        while self.t.tok == Tok::Text {
            let token = self.t;
            let next = self.peek();
            if !(matches!(next.tok, Tok::Semicolon | Tok::BraceClose | Tok::Eof)
                || (next.line
                    && !matches!(
                        next.tok,
                        Tok::Dot
                            | Tok::OptionalDot
                            | Tok::ParenOpen
                            | Tok::BracketOpen
                            | Tok::Tick
                            | Tok::Comma
                            | Tok::Question
                            | Tok::Assign
                            | Tok::PlusMinus
                            | Tok::Star
                            | Tok::Slash
                            | Tok::SlashAssign
                            | Tok::Power
                            | Tok::Nullish
                            | Tok::Binary(_)
                            | Tok::OperatorAssign
                            | Tok::LogicalAssign
                    )
                    && !(next.tok == Tok::Name
                        && matches!(next.word, Word::In | Word::Instanceof))))
            {
                break;
            }
            odd |= token.odd;
            if &self.text[token.start + 1..token.end - 1] == b"use strict" {
                if !simple {
                    return None;
                }
                self.context.strict = true;
            }
            if odd && self.context.strict {
                return None;
            }
            self.next();
            self.semicolon()?;
        }
        Some(())
    }

    /// A statement or a declaration. `top`: of a script or a function, not of a block.
    fn item(&mut self, top: bool) -> R {
        if self.t.tok == Tok::Name && !self.t.odd {
            let word = self.t.word;
            match word {
                Word::Function => return self.function_declaration(top),
                Word::Class => {
                    self.next();
                    return self.class(true);
                },
                Word::Const => {
                    self.next();
                    self.declarations(Kind::Lexical, true, false)?;
                    return self.semicolon();
                },
                Word::Let if self.let_declares() => {
                    self.next();
                    self.declarations(Kind::Lexical, false, false)?;
                    return self.semicolon();
                },
                Word::Async => {
                    let next = self.peek();
                    if next.tok == Tok::Name
                        && next.word == Word::Function
                        && !next.line
                        && !next.odd
                    {
                        return self.function_declaration(top);
                    }
                },
                _ => {},
            }
        }
        self.statement()
    }

    fn let_declares(&mut self) -> bool {
        let next = self.peek();
        match next.tok {
            Tok::BracketOpen | Tok::BraceOpen => true,
            Tok::Name => !matches!(next.word, Word::In | Word::Instanceof) || next.odd,
            _ => false,
        }
    }

    fn function_declaration(&mut self, top: bool) -> R {
        let asynchronous = self.eat_word(Word::Async);
        self.next();
        let generator = self.eat(Tok::Star);
        if !self.is_identifier() {
            return None;
        }
        let name = self.t;
        let kind = if top {
            Kind::Function
        } else if asynchronous || generator {
            Kind::Lexical
        } else {
            Kind::BlockFunction
        };
        self.used(name.id);
        self.declare(name.id, kind)?;
        self.next();
        self.function(Role::Plain, asynchronous, generator, Some(name.word))
    }

    /// Whether the last one had no value though it needs one (`const a`, `let [a]`) is an error, except in
    /// the head of a `for`, where the caller looks at it: gives (how many, one without a value, one with).
    fn declarations(&mut self, kind: Kind, constant: bool, head: bool) -> R<(u32, bool, bool)> {
        let (mut count, mut without, mut with) = (0, false, false);
        loop {
            let pattern = self.t.tok != Tok::Name;
            self.binding(kind)?;
            count += 1;
            if self.eat(Tok::Assign) {
                self.value(head)?;
                with = true;
            } else if constant || pattern {
                without = true;
            }
            if !self.eat(Tok::Comma) {
                break;
            }
        }
        if without && !head {
            return None;
        }
        Some((count, without, with))
    }

    fn block(&mut self) -> R {
        self.expect(Tok::BraceOpen)?;
        let from = self.open();
        while self.t.tok != Tok::BraceClose {
            if self.t.tok == Tok::Eof {
                return None;
            }
            self.item(false)?;
        }
        self.close(from, true)?;
        self.next();
        Some(())
    }

    fn condition(&mut self) -> R {
        self.expect(Tok::ParenOpen)?;
        self.expression(false)?;
        self.expect(Tok::ParenClose)
    }

    fn body(&mut self) -> R {
        self.context.loops += 1;
        self.context.breaks += 1;
        self.statement()?;
        self.context.loops -= 1;
        self.context.breaks -= 1;
        Some(())
    }

    /// What comes after `if (...)` and `else`, where old scripts may write a function.
    fn branch(&mut self) -> R {
        if self.is(Word::Function) && !self.context.strict {
            let from = self.open();
            if self.peek().tok == Tok::Star {
                return None;
            }
            self.function_declaration(false)?;
            return self.close(from, true);
        }
        self.statement()
    }

    fn statement(&mut self) -> R {
        match self.t.tok {
            Tok::BraceOpen => return self.block(),
            Tok::Semicolon => {
                self.next();
                return Some(());
            },
            Tok::Name if !self.t.odd => {},
            _ => return self.expression_statement(),
        }
        match self.t.word {
            Word::Var => {
                self.next();
                self.declarations(Kind::Var, false, false)?;
                self.semicolon()
            },
            Word::If => {
                self.next();
                self.condition()?;
                self.branch()?;
                if self.eat_word(Word::Else) {
                    self.branch()?;
                }
                Some(())
            },
            Word::For => self.for_statement(),
            Word::While => {
                self.next();
                self.condition()?;
                self.body()
            },
            Word::Do => {
                self.next();
                self.body()?;
                if !self.eat_word(Word::While) {
                    return None;
                }
                self.condition()?;
                self.eat(Tok::Semicolon);
                Some(())
            },
            Word::Return => {
                if !self.context.function {
                    return None;
                }
                self.next();
                if !self.t.line
                    && !matches!(self.t.tok, Tok::Semicolon | Tok::BraceClose | Tok::Eof)
                {
                    self.expression(false)?;
                }
                self.semicolon()
            },
            Word::Break | Word::Continue => {
                let next = self.t.word == Word::Continue;
                self.next();
                if self.t.tok == Tok::Name && !self.t.line {
                    if !self.is_identifier() {
                        return None;
                    }
                    let id = self.t.id;
                    let labels = &self.labels[self.context.labels..];
                    if !labels
                        .iter()
                        .any(|(label, is_loop)| *label == id && (*is_loop || !next))
                    {
                        return None;
                    }
                    self.next();
                } else if (if next {
                    self.context.loops
                } else {
                    self.context.breaks
                }) == 0
                {
                    return None;
                }
                self.semicolon()
            },
            Word::Throw => {
                self.next();
                if self.t.line {
                    return None;
                }
                self.expression(false)?;
                self.semicolon()
            },
            Word::Try => self.try_statement(),
            Word::Switch => self.switch(),
            Word::With => {
                if self.context.strict {
                    return None;
                }
                self.next();
                self.condition()?;
                self.statement()
            },
            Word::Debugger => {
                self.next();
                self.semicolon()
            },
            // A declaration where only a statement may stand.
            Word::Function | Word::Class | Word::Const => None,
            Word::Let => {
                let next = self.peek();
                let declares = next.tok == Tok::BracketOpen
                    || (!next.line
                        && matches!(next.tok, Tok::Name | Tok::BraceOpen)
                        && self.let_declares());
                if declares {
                    None
                } else {
                    self.expression_statement()
                }
            },
            Word::Async => {
                let next = self.peek();
                if next.tok == Tok::Name && next.word == Word::Function && !next.line && !next.odd {
                    return None;
                }
                self.expression_statement()
            },
            _ => self.expression_statement(),
        }
    }

    fn expression_statement(&mut self) -> R {
        let id = self.t.id;
        let e = self.expression(false)?;
        if self.t.tok == Tok::Colon && e & NAME != 0 {
            return self.labelled(id);
        }
        self.semicolon()
    }

    fn labelled(&mut self, id: u32) -> R {
        self.next();
        if self.labels[self.context.labels..]
            .iter()
            .any(|(label, _)| *label == id)
        {
            return None;
        }
        // The label belongs to a loop if one follows, with or without more labels between.
        let (t, at) = (self.t, self.at);
        while self.t.tok == Tok::Name && self.t.word > Word::With {
            self.next();
            if !self.eat(Tok::Colon) {
                break;
            }
        }
        let is_loop = self.is(Word::For) || self.is(Word::While) || self.is(Word::Do);
        (self.t, self.at) = (t, at);
        self.labels.push((id, is_loop));
        if self.is(Word::Function) {
            if self.context.strict || self.peek().tok == Tok::Star {
                return None;
            }
            self.function_declaration(false)?;
        } else {
            self.statement()?;
        }
        self.labels.pop();
        Some(())
    }

    fn try_statement(&mut self) -> R {
        self.next();
        self.block()?;
        let mut good = false;
        if self.eat_word(Word::Catch) {
            good = true;
            let from = self.open();
            if self.eat(Tok::ParenOpen) {
                let kind = if self.t.tok == Tok::Name {
                    Kind::Catch
                } else {
                    Kind::Lexical
                };
                self.binding(kind)?;
                self.expect(Tok::ParenClose)?;
            }
            self.expect(Tok::BraceOpen)?;
            while self.t.tok != Tok::BraceClose {
                if self.t.tok == Tok::Eof {
                    return None;
                }
                self.item(false)?;
            }
            self.close(from, true)?;
            self.next();
        }
        if self.eat_word(Word::Finally) {
            good = true;
            self.block()?;
        }
        good.then_some(())
    }

    fn switch(&mut self) -> R {
        self.next();
        self.condition()?;
        self.expect(Tok::BraceOpen)?;
        let from = self.open();
        self.context.breaks += 1;
        let mut default = false;
        while self.t.tok != Tok::BraceClose {
            if self.eat_word(Word::Case) {
                self.expression(false)?;
            } else if self.eat_word(Word::Default) && !default {
                default = true;
            } else {
                return None;
            }
            self.expect(Tok::Colon)?;
            while self.t.tok != Tok::BraceClose && !self.is(Word::Case) && !self.is(Word::Default) {
                if self.t.tok == Tok::Eof {
                    return None;
                }
                self.item(false)?;
            }
        }
        self.context.breaks -= 1;
        self.close(from, true)?;
        self.next();
        Some(())
    }

    fn for_statement(&mut self) -> R {
        self.next();
        let waits = self.eat_word(Word::Await);
        if waits && !self.context.asynchronous {
            return None;
        }
        self.expect(Tok::ParenOpen)?;
        let from = self.open();
        let start = self.t;
        // Whether the head can be one of `in` or `of`, and whether it can be one with semicolons.
        let (mut each, mut plain) = (false, true);
        if self.t.tok == Tok::Semicolon {
        } else if self.eat_word(Word::Var) {
            let pattern = self.t.tok != Tok::Name;
            let (count, without, with) = self.declarations(Kind::Var, false, true)?;
            // `for (var a = 1 in b)` is for old scripts.
            let old = with && !pattern && !self.context.strict && self.is(Word::In);
            (each, plain) = (count == 1 && (!with || old), !without);
        } else if self.is(Word::Const) || (self.is(Word::Let) && self.let_declares()) {
            self.next();
            let (count, without, with) =
                self.declarations(Kind::Lexical, start.word == Word::Const, true)?;
            (each, plain) = (count == 1 && !with, !without);
        } else {
            let e = self.assignment(true)?;
            let is_let = start.word == Word::Let && start.tok == Tok::Name;
            each = e & TARGET != 0
                && !(is_let && self.is(Word::Of))
                && !(e & ASYNC != 0 && !start.odd && !waits && self.is(Word::Of));
            plain = e & INIT == 0;
            while plain && self.eat(Tok::Comma) {
                self.value(true)?;
                each = false;
            }
        }
        if self.is(Word::Of) || (self.is(Word::In) && !waits) {
            if !each {
                return None;
            }
            let of = self.t.word == Word::Of;
            self.next();
            if of {
                self.value(false)?;
            } else {
                self.expression(false)?;
            }
        } else {
            if !plain || waits {
                return None;
            }
            self.expect(Tok::Semicolon)?;
            if self.t.tok != Tok::Semicolon {
                self.expression(false)?;
            }
            self.expect(Tok::Semicolon)?;
            if self.t.tok != Tok::ParenClose {
                self.expression(false)?;
            }
        }
        self.expect(Tok::ParenClose)?;
        self.body()?;
        self.close(from, true)
    }

    // Functions and classes.

    /// From the `(` of the parameters to after the `}`.
    fn function(
        &mut self,
        role: Role,
        asynchronous: bool,
        generator: bool,
        name: Option<Word>,
    ) -> R {
        let outer = self.enter(role, asynchronous, generator);
        let from = self.open();
        let before = (self.not_strict, self.twice);
        (self.not_strict, self.twice) = (false, false);
        if let Some(name) = name {
            self.bound(name)?;
        }
        self.expect(Tok::ParenOpen)?;
        let simple = self.parameters(role)?;
        self.function_body(role, simple)?;
        (self.not_strict, self.twice) = before;
        self.close(from, false)?;
        self.context = outer;
        // Only now, so that the token after the function is read outside it.
        self.next();
        Some(())
    }

    fn enter(&mut self, role: Role, asynchronous: bool, generator: bool) -> Context {
        let outer = self.context;
        self.functions += 1;
        let arrow = role == Role::Arrow;
        let method = !matches!(role, Role::Arrow | Role::Plain);
        self.context = Context {
            strict: outer.strict,
            function: true,
            generator,
            asynchronous,
            parameters: true,
            super_property: method || (arrow && outer.super_property),
            super_call: role == Role::DerivedConstructor || (arrow && outer.super_call),
            new_target: !arrow || outer.new_target,
            field: arrow && outer.field,
            static_block: false,
            loops: 0,
            breaks: 0,
            labels: self.labels.len(),
            number: self.functions,
        };
        outer
    }

    /// From after the `(` to after the `)`. Gives whether they are all plain names.
    fn parameters(&mut self, role: Role) -> R<bool> {
        let mut simple = true;
        let mut count = 0;
        while self.t.tok != Tok::ParenClose {
            count += 1;
            if self.eat(Tok::Dots) {
                if role == Role::Setter {
                    return None;
                }
                self.binding(Kind::Parameter)?;
                simple = false;
                break;
            }
            simple &= self.t.tok == Tok::Name;
            self.binding(Kind::Parameter)?;
            if self.eat(Tok::Assign) {
                self.value(false)?;
                simple = false;
            }
            if self.t.tok != Tok::ParenClose {
                self.expect(Tok::Comma)?;
            }
        }
        self.expect(Tok::ParenClose)?;
        let good = match role {
            Role::Getter => count == 0,
            Role::Setter => count == 1,
            _ => true,
        };
        good.then_some(simple)
    }

    /// From the `{` to the `}`, which stays the token.
    fn function_body(&mut self, role: Role, simple: bool) -> R {
        self.context.parameters = false;
        self.expect(Tok::BraceOpen)?;
        self.directives(simple)?;
        if self.context.strict && self.not_strict {
            return None;
        }
        if self.twice && (self.context.strict || !simple || role != Role::Plain) {
            return None;
        }
        while self.t.tok != Tok::BraceClose {
            if self.t.tok == Tok::Eof {
                return None;
            }
            self.item(true)?;
        }
        Some(())
    }

    /// An arrow function. The token is its first parameter or the `(`.
    fn arrow(&mut self, asynchronous: bool, no_in: bool) -> R<E> {
        let outer = self.enter(Role::Arrow, asynchronous, false);
        // `yield` and `await` around the function still count in its parameters.
        self.context.generator = outer.generator;
        self.context.asynchronous |= outer.asynchronous;
        self.context.static_block = outer.static_block;
        let from = self.open();
        let before = (self.not_strict, self.twice);
        (self.not_strict, self.twice) = (false, false);
        let simple = if self.eat(Tok::ParenOpen) {
            self.parameters(Role::Arrow)?
        } else {
            self.binding_name(Kind::Parameter)?;
            true
        };
        if self.t.line || !self.eat(Tok::Arrow) {
            return None;
        }
        self.context.generator = false;
        self.context.asynchronous = asynchronous;
        self.context.static_block = false;
        let braces = self.t.tok == Tok::BraceOpen;
        if braces {
            self.function_body(Role::Arrow, simple)?;
        } else {
            self.context.parameters = false;
            if self.twice {
                return None;
            }
            self.value(no_in)?;
        }
        (self.not_strict, self.twice) = before;
        self.close(from, false)?;
        self.context = outer;
        if braces {
            self.next();
        }
        Some(ARROW)
    }

    /// After the word `class`.
    fn class(&mut self, declares: bool) -> R {
        let strict = self.context.strict;
        self.context.strict = true;
        if self.t.tok == Tok::Name && !self.is(Word::Extends) {
            if !self.is_identifier() {
                return None;
            }
            self.bound(self.t.word)?;
            self.used(self.t.id);
            if declares {
                self.declare(self.t.id, Kind::Lexical)?;
            }
            self.next();
        } else if declares {
            return None;
        }
        let derived = self.eat_word(Word::Extends);
        let private = (self.private_declared.len(), self.private_used.len());
        self.classes += 1;
        if derived {
            let e = self.left_side()?;
            if e & (INIT | ARROW) != 0 {
                return None;
            }
        }
        self.expect(Tok::BraceOpen)?;
        let mut constructor = false;
        while self.t.tok != Tok::BraceClose {
            if !self.eat(Tok::Semicolon) {
                self.member(derived, &mut constructor)?;
            }
        }
        self.classes -= 1;
        // What this class does not declare, one around it must.
        let mut kept = private.1;
        for at in private.1..self.private_used.len() {
            let id = self.private_used[at];
            if !self.private_declared[private.0..]
                .iter()
                .any(|(declared, _)| *declared == id)
            {
                if self.classes == 0 {
                    return None;
                }
                self.private_used[kept] = id;
                kept += 1;
            }
        }
        self.private_used.truncate(kept);
        self.private_declared.truncate(private.0);
        self.context.strict = strict;
        self.next();
        Some(())
    }

    /// Whether the word before was a modifier and not itself the name of the member.
    fn modifies(&self) -> bool {
        !matches!(
            self.t.tok,
            Tok::ParenOpen
                | Tok::Assign
                | Tok::Semicolon
                | Tok::BraceClose
                | Tok::Comma
                | Tok::Colon
                | Tok::Eof
        )
    }

    fn member(&mut self, derived: bool, constructor: &mut bool) -> R {
        let mut fixed = false;
        let mut name = None;
        if self.is(Word::Static) {
            let token = self.t;
            self.next();
            if self.t.tok == Tok::BraceOpen {
                return self.static_block();
            }
            if self.modifies() {
                fixed = true;
            } else {
                name = Some(Property {
                    token,
                    computed: false,
                });
            }
        }
        let (mut role, mut asynchronous, mut generator) = (Role::Method, false, false);
        if name.is_none() && (self.is(Word::Get) || self.is(Word::Set) || self.is(Word::Async)) {
            let token = self.t;
            self.next();
            let ends_line = self.t.line && token.word == Word::Async;
            if self.modifies()
                && !ends_line
                && !(self.t.tok == Tok::Star && token.word != Word::Async)
            {
                match token.word {
                    Word::Get => role = Role::Getter,
                    Word::Set => role = Role::Setter,
                    _ => asynchronous = true,
                }
            } else {
                name = Some(Property {
                    token,
                    computed: false,
                });
            }
        }
        if name.is_none() {
            generator = self.eat(Tok::Star);
            name = Some(self.property_name(true)?);
        }
        let name = name?;
        let special = asynchronous || generator || role != Role::Method;
        let is = |known: Word, text: &[u8]| {
            !name.computed
                && match name.token.tok {
                    Tok::Name => name.token.word == known,
                    Tok::Text => &self.text[name.token.start + 1..name.token.end - 1] == text,
                    _ => false,
                }
        };
        let is_constructor = is(Word::Constructor, b"constructor");
        let is_prototype = !name.computed
            && match name.token.tok {
                Tok::Name => self.name_text(self.names[name.token.id as usize]) == b"prototype",
                Tok::Text => &self.text[name.token.start + 1..name.token.end - 1] == b"prototype",
                _ => false,
            };
        if fixed && is_prototype {
            return None;
        }
        if name.token.tok == Tok::Private && !name.computed {
            if name.token.word == Word::Constructor {
                return None;
            }
            // A getter and a setter may share a name.
            let half = match role {
                Role::Getter => 1,
                Role::Setter => 2,
                _ => 3,
            } | if fixed { 4 } else { 0 };
            self.private_declare(name.token.id, half)?;
        }
        if self.t.tok == Tok::ParenOpen {
            if is_constructor && !fixed {
                if special || *constructor {
                    return None;
                }
                *constructor = true;
                role = if derived {
                    Role::DerivedConstructor
                } else {
                    Role::Constructor
                };
            }
            return self.function(role, asynchronous, generator, None);
        }
        if special || is_constructor {
            return None;
        }
        if self.eat(Tok::Assign) {
            let outer = self.enter_field();
            self.value(false)?;
            self.context = outer;
        }
        self.semicolon()
    }

    fn private_declare(&mut self, id: u32, half: u8) -> R {
        // The names of the classes around this one are in the same list, so each has the depth of its class.
        let class = self.classes;
        for (old, what) in self.private_declared.iter().rev() {
            if *old == id && u32::from(*what >> 3) == class & 31 {
                let (old, new) = (what & 7, half);
                if old & 3 == 3 || new & 3 == 3 || old & new & 3 != 0 || (old ^ new) & 4 != 0 {
                    return None;
                }
            }
        }
        self.private_declared
            .push((id, half | ((class & 31) as u8) << 3));
        Some(())
    }

    fn enter_field(&mut self) -> Context {
        let outer = self.enter(Role::Method, false, false);
        self.context.function = false;
        self.context.parameters = false;
        self.context.field = true;
        outer
    }

    fn static_block(&mut self) -> R {
        let outer = self.enter_field();
        self.context.static_block = true;
        self.next();
        let from = self.open();
        while self.t.tok != Tok::BraceClose {
            if self.t.tok == Tok::Eof {
                return None;
            }
            self.item(true)?;
        }
        self.close(from, false)?;
        self.context = outer;
        self.next();
        Some(())
    }

    /// The name of a property or a member, up to the token after it.
    fn property_name(&mut self, private: bool) -> R<Property> {
        let token = self.t;
        let mut computed = false;
        match token.tok {
            Tok::Name => {},
            Tok::Private if private => {},
            Tok::Number | Tok::Text => {
                if token.odd && self.context.strict {
                    return None;
                }
            },
            Tok::BracketOpen => {
                computed = true;
                self.next();
                self.value(false)?;
                if self.t.tok != Tok::BracketClose {
                    return None;
                }
            },
            _ => return None,
        }
        self.next();
        Some(Property { token, computed })
    }

    // Expressions.

    fn expression(&mut self, no_in: bool) -> R<E> {
        let e = self.value(no_in)?;
        if self.t.tok != Tok::Comma {
            return Some(e);
        }
        while self.eat(Tok::Comma) {
            self.value(no_in)?;
        }
        Some(OTHER)
    }

    /// An assignment expression that is a value and not a pattern.
    fn value(&mut self, no_in: bool) -> R<E> {
        let e = self.assignment(no_in)?;
        (e & INIT == 0).then_some(e)
    }

    fn assignment(&mut self, no_in: bool) -> R<E> {
        if self.context.generator && self.t.tok == Tok::Name && self.t.word == Word::Yield {
            return self.yields(no_in);
        }
        self.arrow_at = self.t.start;
        let e = self.conditional(no_in)?;
        match self.t.tok {
            Tok::Assign => {
                if e & TARGET == 0 {
                    return None;
                }
                self.next();
                self.value(no_in)?;
                Some(DEFAULT)
            },
            Tok::OperatorAssign | Tok::LogicalAssign | Tok::SlashAssign => {
                if e & SIMPLE == 0 {
                    return None;
                }
                self.next();
                self.value(no_in)?;
                Some(OTHER)
            },
            _ => Some(e),
        }
    }

    fn yields(&mut self, no_in: bool) -> R<E> {
        if self.context.parameters || self.t.odd {
            return None;
        }
        self.next();
        if self.t.line {
            return Some(OTHER);
        }
        if self.eat(Tok::Star) {
            self.value(no_in)?;
            return Some(OTHER);
        }
        let ends = matches!(
            self.t.tok,
            Tok::ParenClose
                | Tok::BracketClose
                | Tok::BraceClose
                | Tok::Comma
                | Tok::Semicolon
                | Tok::Colon
                | Tok::Eof
        ) || self.is(Word::In)
            || self.is(Word::Of);
        if !ends {
            self.value(no_in)?;
        }
        Some(OTHER)
    }

    fn conditional(&mut self, no_in: bool) -> R<E> {
        let e = self.binary(0, no_in)?;
        if self.t.tok != Tok::Question || e & ARROW != 0 {
            return Some(e);
        }
        if e & INIT != 0 {
            return None;
        }
        self.next();
        self.value(false)?;
        self.expect(Tok::Colon)?;
        self.value(no_in)?;
        Some(OTHER)
    }

    fn precedence(&self, no_in: bool) -> u8 {
        match self.t.tok {
            Tok::Binary(precedence) => precedence,
            Tok::Nullish => 1,
            Tok::PlusMinus => 9,
            Tok::Star | Tok::Slash => 10,
            Tok::Power => 11,
            Tok::Name if !self.t.odd => match self.t.word {
                Word::Instanceof => 7,
                Word::In if !no_in => 7,
                _ => 0,
            },
            _ => 0,
        }
    }

    /// Operators that bind more than `least`.
    fn binary(&mut self, least: u8, no_in: bool) -> R<E> {
        let mut left = if self.t.tok == Tok::Private {
            // `#a in b`.
            self.private_use()?;
            self.next();
            if !self.is(Word::In) || no_in || least >= 7 {
                return None;
            }
            OTHER
        } else {
            self.unary(no_in)?
        };
        loop {
            let precedence = self.precedence(no_in);
            if precedence <= least {
                return Some(left);
            }
            if left & (INIT | ARROW) != 0 {
                return None;
            }
            let nullish = self.t.tok == Tok::Nullish;
            let power = precedence == 11;
            if power && left & UNARY != 0 {
                return None;
            }
            self.next();
            let right = self.binary(precedence - u8::from(power), no_in)?;
            if right & (INIT | ARROW) != 0 {
                return None;
            }
            if precedence <= 2 {
                let mixed = if nullish { LOGIC } else { NULLISH };
                if (left | right) & mixed != 0 {
                    return None;
                }
                left = if nullish { NULLISH } else { LOGIC };
            } else {
                left = OTHER;
            }
        }
    }

    fn unary(&mut self, no_in: bool) -> R<E> {
        match self.t.tok {
            Tok::PlusMinus | Tok::Not => {
                self.next();
                self.operand(no_in)?;
                return Some(UNARY);
            },
            Tok::Step => {
                self.next();
                let e = self.operand(no_in)?;
                return (e & SIMPLE != 0).then_some(OTHER);
            },
            Tok::Name if !self.t.odd => match self.t.word {
                Word::Typeof | Word::Void => {
                    self.next();
                    self.operand(no_in)?;
                    return Some(UNARY);
                },
                Word::Delete => {
                    self.next();
                    let e = self.operand(no_in)?;
                    // Not a variable, and not `#name`, which leaves no mark here.
                    if e & SIMPLE != 0 && e & TARGET != 0 && e & NAME != 0 && self.context.strict {
                        return None;
                    }
                    return Some(UNARY);
                },
                Word::Await if self.context.asynchronous => {
                    if self.context.parameters {
                        return None;
                    }
                    self.next();
                    self.operand(no_in)?;
                    return Some(UNARY);
                },
                _ => {},
            },
            _ => {},
        }
        let e = self.left_side_or_arrow(no_in)?;
        if self.t.tok == Tok::Step && !self.t.line {
            if e & SIMPLE == 0 {
                return None;
            }
            self.next();
            return Some(OTHER);
        }
        Some(e)
    }

    fn operand(&mut self, no_in: bool) -> R<E> {
        let e = self.unary(no_in)?;
        (e & (INIT | ARROW) == 0).then_some(e)
    }

    fn private_use(&mut self) -> R {
        if self.classes == 0 {
            return None;
        }
        self.private_used.push(self.t.id);
        Some(())
    }

    fn left_side(&mut self) -> R<E> {
        self.arrow_at = usize::MAX;
        self.left_side_or_arrow(false)
    }

    /// A value with its calls and properties.
    fn left_side_or_arrow(&mut self, no_in: bool) -> R<E> {
        let start = self.t;
        let arrow = self.arrow_at == start.start;
        let mut e = if self.is(Word::New) {
            self.new_expression()?
        } else {
            self.primary(no_in)?
        };
        if e & ARROW != 0 {
            return Some(e);
        }
        let mut chain = false;
        loop {
            match self.t.tok {
                Tok::Dot | Tok::OptionalDot | Tok::BracketOpen | Tok::ParenOpen | Tok::Tick => {},
                _ => return Some(e),
            }
            if e & INIT != 0 {
                return None;
            }
            match self.t.tok {
                Tok::ParenOpen => {
                    let asynchronous = e & ASYNC != 0 && !self.t.line && arrow && !start.odd;
                    let arguments = (self.t, self.at);
                    let good = self.arguments();
                    if asynchronous
                        && (good.is_none() || (self.t.tok == Tok::Arrow && !self.t.line))
                    {
                        // `async (a) => b`: read what looked like arguments again as parameters.
                        (self.t, self.at) = arguments;
                        return self.arrow(true, no_in);
                    }
                    if good? & INIT != 0 {
                        return None;
                    }
                    e = OTHER;
                },
                Tok::Tick => {
                    if chain {
                        return None;
                    }
                    self.template(true)?;
                    e = OTHER;
                },
                _ => {
                    if self.t.tok == Tok::OptionalDot {
                        chain = true;
                        if matches!(
                            self.peek().tok,
                            Tok::ParenOpen | Tok::BracketOpen | Tok::Tick
                        ) {
                            self.next();
                            if self.t.tok == Tok::Tick {
                                return None;
                            }
                            e = OTHER;
                            continue;
                        }
                    }
                    self.property()?;
                    e = if chain { OTHER } else { SIMPLE | TARGET };
                },
            }
        }
    }

    /// `.a`, `.#a` or `[a]`.
    fn property(&mut self) -> R {
        if self.eat(Tok::BracketOpen) {
            self.expression(false)?;
            return self.expect(Tok::BracketClose);
        }
        self.next();
        match self.t.tok {
            Tok::Name => {},
            Tok::Private => self.private_use()?,
            _ => return None,
        }
        self.next();
        Some(())
    }

    fn arguments(&mut self) -> R<E> {
        self.next();
        let mut init = 0;
        while self.t.tok != Tok::ParenClose {
            self.eat(Tok::Dots);
            init |= self.assignment(false)? & INIT;
            if self.t.tok != Tok::ParenClose {
                self.expect(Tok::Comma)?;
            }
        }
        self.next();
        Some(init)
    }

    fn new_expression(&mut self) -> R<E> {
        self.next();
        if self.eat(Tok::Dot) {
            let good = self.t.tok == Tok::Name
                && !self.t.odd
                && &self.text[self.t.start..self.t.end] == b"target"
                && self.context.new_target;
            self.next();
            return good.then_some(OTHER);
        }
        self.arrow_at = usize::MAX;
        let e = if self.is(Word::New) {
            self.new_expression()?
        } else if self.is(Word::Import) {
            return None;
        } else {
            self.primary(false)?
        };
        if e & (INIT | ARROW) != 0 {
            return None;
        }
        loop {
            match self.t.tok {
                Tok::Dot | Tok::BracketOpen => self.property()?,
                Tok::Tick => self.template(true)?,
                Tok::ParenOpen => {
                    return (self.arguments()? == 0).then_some(OTHER);
                },
                Tok::OptionalDot => return None,
                _ => return Some(OTHER),
            }
        }
    }

    fn primary(&mut self, no_in: bool) -> R<E> {
        let can_be_arrow = self.arrow_at == self.t.start;
        match self.t.tok {
            Tok::Name => {},
            Tok::Number | Tok::Text => {
                if self.t.odd && self.context.strict {
                    return None;
                }
                self.next();
                return Some(OTHER);
            },
            Tok::ParenOpen => return self.parentheses(can_be_arrow, no_in),
            Tok::BraceOpen => return self.object(),
            Tok::BracketOpen => return self.array(),
            Tok::Tick => {
                self.template(false)?;
                return Some(OTHER);
            },
            Tok::Slash | Tok::SlashAssign => {
                self.regexp()?;
                return Some(OTHER);
            },
            _ => return None,
        }
        if !self.t.odd {
            match self.t.word {
                Word::Function => {
                    self.next();
                    self.function_value(false)?;
                    return Some(OTHER);
                },
                Word::Class => {
                    self.next();
                    self.class(false)?;
                    return Some(OTHER);
                },
                Word::This | Word::Null | Word::True | Word::False => {
                    self.next();
                    return Some(OTHER);
                },
                Word::Super => {
                    self.next();
                    let good = match self.t.tok {
                        Tok::Dot => self.context.super_property && self.peek().tok == Tok::Name,
                        Tok::BracketOpen => self.context.super_property,
                        Tok::ParenOpen => self.context.super_call,
                        _ => false,
                    };
                    return good.then_some(OTHER);
                },
                Word::Import => {
                    self.next();
                    self.expect(Tok::ParenOpen)?;
                    self.value(false)?;
                    if self.eat(Tok::Comma) && self.t.tok != Tok::ParenClose {
                        self.value(false)?;
                        self.eat(Tok::Comma);
                    }
                    self.expect(Tok::ParenClose)?;
                    return Some(OTHER);
                },
                Word::Async => {
                    let next = self.peek();
                    if next.tok == Tok::Name && !next.line {
                        if next.word == Word::Function && !next.odd {
                            self.next();
                            self.next();
                            self.function_value(true)?;
                            return Some(OTHER);
                        }
                        if can_be_arrow && next.word > Word::With {
                            let before = (self.t, self.at);
                            self.next();
                            if self.peek().tok == Tok::Arrow {
                                return self.arrow(true, no_in);
                            }
                            // `for (async of a)` and `for (async in a)`.
                            (self.t, self.at) = before;
                        }
                    }
                },
                _ => {},
            }
        }
        if !self.is_identifier() {
            return None;
        }
        if can_be_arrow {
            let next = self.byte(self.at);
            // Most names are not followed by an arrow; do not read a token to find out.
            if matches!(next, b'=' | b' ' | b'\t' | b'/' | b'\n' | b'\r')
                && self.peek().tok == Tok::Arrow
            {
                return self.arrow(false, no_in);
            }
        }
        let token = self.t;
        self.used(token.id);
        self.next();
        let mut e = NAME;
        if !(self.context.strict && matches!(token.word, Word::Eval | Word::Arguments)) {
            e |= SIMPLE | TARGET;
        }
        if token.word == Word::Async {
            e |= ASYNC;
        }
        Some(e)
    }

    /// After the word `function` in an expression.
    fn function_value(&mut self, asynchronous: bool) -> R {
        let generator = self.eat(Tok::Star);
        let mut name = None;
        if self.t.tok == Tok::Name {
            // Its name is read as if inside it.
            let good = match self.t.word {
                Word::Yield => !generator && !self.context.strict,
                Word::Await => !asynchronous && !self.context.static_block,
                Word::Reserved | Word::Let | Word::Static => !self.context.strict,
                word => word > Word::With,
            };
            if !good {
                return None;
            }
            name = Some(self.t.word);
            self.used(self.t.id);
            self.next();
        }
        self.function(Role::Plain, asynchronous, generator, name)
    }

    fn parentheses(&mut self, can_be_arrow: bool, no_in: bool) -> R<E> {
        let start = (self.t, self.at);
        let inside = self.in_parentheses();
        if can_be_arrow && (inside.is_none() || (self.t.tok == Tok::Arrow && !self.t.line)) {
            // Parameters after all. What cannot be parameters either gives the error now.
            // `()`, `(a, )` and `(a, ...b)` are no values.
            if inside.is_none() && !matches!(self.t.tok, Tok::ParenClose | Tok::Dots) {
                return None;
            }
            (self.t, self.at) = start;
            return self.arrow(false, no_in);
        }
        let e = inside?;
        if e & INIT != 0 {
            return None;
        }
        Some(if e & SIMPLE != 0 {
            SIMPLE | TARGET
        } else {
            OTHER
        })
    }

    fn in_parentheses(&mut self) -> R<E> {
        self.next();
        let mut e = self.assignment(false)?;
        let mut init = e & INIT;
        while self.eat(Tok::Comma) {
            init |= self.assignment(false)? & INIT;
            e = OTHER;
        }
        self.expect(Tok::ParenClose)?;
        Some(e | init)
    }

    fn array(&mut self) -> R<E> {
        self.next();
        let (mut target, mut init) = (TARGET, 0);
        while self.t.tok != Tok::BracketClose {
            if self.eat(Tok::Comma) {
                continue;
            }
            let rest = self.eat(Tok::Dots);
            let e = self.assignment(false)?;
            init |= e & INIT;
            if e & (TARGET | DEFAULT) == 0 || (rest && e & TARGET == 0) {
                target = 0;
            }
            if self.t.tok != Tok::BracketClose {
                self.expect(Tok::Comma)?;
                if rest {
                    target = 0;
                }
            }
        }
        self.next();
        Some(target | init)
    }

    fn object(&mut self) -> R<E> {
        self.next();
        let (mut target, mut init) = (TARGET, 0);
        let mut proto = false;
        while self.t.tok != Tok::BraceClose {
            if self.eat(Tok::Dots) {
                let e = self.assignment(false)?;
                init |= e & INIT;
                if e & SIMPLE == 0 || self.t.tok == Tok::Comma {
                    target = 0;
                }
            } else {
                let e = self.object_member(&mut proto)?;
                init |= e & INIT;
                target &= e;
            }
            if self.t.tok != Tok::BraceClose {
                self.expect(Tok::Comma)?;
            }
        }
        self.next();
        Some(target | init)
    }

    /// Gives TARGET if the member can stand in a pattern.
    fn object_member(&mut self, proto: &mut bool) -> R<E> {
        let token = self.t;
        let (mut role, mut asynchronous) = (Role::Method, false);
        let mut name = None;
        if token.tok == Tok::Name {
            let identifier = self.is_identifier();
            self.next();
            match self.t.tok {
                Tok::Comma | Tok::BraceClose | Tok::Assign => {
                    if !identifier {
                        return None;
                    }
                    self.used(token.id);
                    let forbidden =
                        self.context.strict && matches!(token.word, Word::Eval | Word::Arguments);
                    let target = if forbidden { 0 } else { TARGET };
                    if self.eat(Tok::Assign) {
                        self.value(false)?;
                        return Some(target | INIT);
                    }
                    return Some(target);
                },
                Tok::Colon | Tok::ParenOpen => {
                    name = Some(Property {
                        token,
                        computed: false,
                    })
                },
                _ if token.odd => return None,
                _ => match token.word {
                    Word::Get => role = Role::Getter,
                    Word::Set => role = Role::Setter,
                    Word::Async if !self.t.line => asynchronous = true,
                    _ => return None,
                },
            }
        }
        let mut generator = false;
        let name = match name {
            Some(name) => name,
            None => {
                generator = self.eat(Tok::Star);
                if generator && role != Role::Method {
                    return None;
                }
                self.property_name(false)?
            },
        };
        if self.t.tok == Tok::ParenOpen {
            self.function(role, asynchronous, generator, None)?;
            return Some(OTHER);
        }
        if role != Role::Method || asynchronous || generator {
            return None;
        }
        self.expect(Tok::Colon)?;
        let is_proto = !name.computed
            && match name.token.tok {
                Tok::Name => name.token.word == Word::Proto,
                Tok::Text => &self.text[name.token.start + 1..name.token.end - 1] == b"__proto__",
                _ => false,
            };
        let e = self.assignment(false)?;
        let mut init = e & INIT;
        if is_proto {
            // Twice is an error in an object and none in a pattern.
            if *proto {
                init = INIT;
            }
            *proto = true;
        }
        Some(
            if e & (TARGET | DEFAULT) != 0 {
                TARGET
            } else {
                0
            } | init,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Checker;

    fn good(text: &str) -> bool {
        Checker::new(text.as_bytes()).script().is_ok()
    }

    #[test]
    fn scripts_are_accepted() {
        for text in [
            "",
            "a",
            "a\nb",
            "a;b",
            "var a=1,b;let c;const d=2",
            "if(a)b;else c",
            "a?b:c?d:e",
            "(a,b)",
            "a=b=c",
            "()=>1",
            "(a,)=>1",
            "(...a)=>1",
            "a=>b=>c",
            "(a,b=1,{c,d:[e]={}},...f)=>{}",
            "async a=>await a",
            "async(a)=>{await a}",
            "async()",
            "async(a,b)",
            "async function a(){for await(b of c);}",
            "({a=1})=>a",
            "({a=1}={})",
            "[a,b.c,...d]=e",
            "({a,b:c.d,...e}=f)",
            "[a=1]=b",
            "(a)=1",
            "(a.b)=1",
            "a/b/c",
            "a=/b/g",
            "`a${b}c${`d${e}`}`",
            "a`\\u`",
            "function a(){return}",
            "function*a(){yield;yield a;yield*b}",
            "class a extends b{constructor(){super();super.c}static d=1;#e;get f(){return this.#e}static{}}",
            "class a{'constructor'(){}static async*b(){}get(){}set(){}static(){}async(){}}",
            "class a{#b;c(){return #b in this}}",
            "a:for(;;){continue a;break a}",
            "a:b:while(1)continue a",
            "for(var a in b);",
            "for(let a of b);",
            "for(const[a,b]of c);",
            "for(a.b in c);",
            "for([a]of b);",
            "for(let a=0,b=1;a<b;a++);",
            "for(var a=1 in b);",
            "try{}catch{}",
            "try{}catch(a){var a}finally{}",
            "switch(a){case 1:case 2:break;default:}",
            "do a;while(b)c",
            "a\n++b",
            "a++\nb",
            "new a",
            "new a.b(c).d",
            "new new a(b)(c)",
            "a?.b?.[c]?.(d)",
            "a?.5:1",
            "a??b",
            "(a||b)??c",
            "a**b**c",
            "(-a)**b",
            "typeof a in b",
            "var yield,let,static,async,of,get,set,await",
            "let\na",
            "var{a,b:c,...d}=e",
            "function a(b,b){}",
            "{function a(){}function a(){}}",
            "a={get b(){},set b(c){},async d(){},*e(){},async*f(){},[g]:1,'h':2,3:4}",
            "a={get:1,set,async,await:2,if:3,new(){}}",
            "a.if.class",
            "'use strict';a",
            "0x1f;0b1;0o7;1_000;.5;5.;1e3;1n;017",
            "import('a')",
            "<!-- a\nb\n--> c",
            "if(a)function b(){}",
            "var a;var a;function a(){}",
            "\\u0061=1",
            "function a(){new.target;()=>new.target}",
            "a={__proto__:1,'b':2}",
            "({__proto__:a,__proto__:b}=c)",
            "async\n(a)",
            "x=async function(){}",
            "for(async of=>1;;);",
            "for(let in a);",
            "let=1;let.a",
            "let of=1",
            "for(let of of a);",
            "a=b\n/c/d",
            "a={}/1",
            "(function(){})()",
            "!function(){}()",
            "a=function b(){}",
            "return_",
            "a=yield=>1",
            "a=>{}\nb",
            "\"\\0\"",
            "a\u{2028}b",
            "x={a:1}.b",
            "a<b>c",
            "if(a);else;",
            "var a=b=>c,d",
            "(a={b:1})",
            "((a))=1",
            "[(a)]=1",
            "delete a",
            "delete a.b",
            "a=b?(c,d):e=>f",
            "a?(b):c=>d",
        ] {
            assert!(good(text), "{text}");
        }
    }

    #[test]
    fn errors_are_found() {
        for text in [
            "(",
            ")",
            "a b",
            "{",
            "}",
            "a=",
            "1=2",
            "a+b=c",
            "({a=1})",
            "({a=1}).b",
            "[{a=1}]",
            "f({a=1})",
            "()",
            "(a,)",
            "(...a)",
            "()+1",
            "a+()=>1",
            "a||b=>c",
            "(a)\n=>b",
            "({a})=1",
            "([a])=1",
            "({a:1})=1",
            "[...a,b]=c",
            "(a,a)=>1",
            "(a.b)=>1",
            "((a))=>1",
            "let a;let a",
            "let a;var a",
            "var a;let a",
            "let a;{var a}",
            "{var a}let a",
            "function a(b){let b}",
            "try{}catch(a){let a}",
            "try{}catch([a]){var a}",
            "const a",
            "let[a]",
            "let let",
            "return",
            "break",
            "continue",
            "a:break b",
            "a:{continue a}",
            "a:a:1",
            "function a(){break}",
            "while(1)function a(){}",
            "if(a)let b",
            "if(a)class b{}",
            "for(let a,b of c);",
            "for(a=1 of b);",
            "for(let a=1 of b);",
            "for(let of a);",
            "for(async of a);",
            "for(;;",
            "try{}",
            "switch(a){default:default:}",
            "throw\na",
            "a\n?.`b`",
            "a?.b=1",
            "new a?.b",
            "a??b||c",
            "a&&b??c",
            "-a**b",
            "a++++",
            "++a++",
            "a++b",
            "'a",
            "'a\nb'",
            "`a",
            "/a",
            "/a/gg",
            "/a/x",
            "0x",
            "1__0",
            "1_",
            "3a",
            "08n",
            "'\\x1'",
            "'\\u{110000}'",
            "`\\1`",
            "'use strict';017",
            "'use strict';'\\1'",
            "'use strict';with(a);",
            "'use strict';eval=1",
            "'use strict';var public",
            "'use strict';delete a",
            "'use strict';function a(b,b){}",
            "function a(b,b){'use strict'}",
            "function eval(){'use strict'}",
            "function a(b=1){'use strict'}",
            "function a(b,b=1){}",
            "'use strict';if(a)function b(){}",
            "'use strict';{function a(){}function a(){}}",
            "super.a",
            "super()",
            "function a(){super.b}",
            "class a{constructor(){super()}}",
            "new.target",
            "class a{constructor(){}constructor(){}}",
            "class a{get constructor(){}}",
            "class a{static prototype(){}}",
            "class a{b(){this.#c}}",
            "class a{#b;#b}",
            "a.#b",
            "class a{#constructor}",
            "class{}",
            "class a{b=arguments}",
            "function*a(){yield=1}",
            "function*a(b=yield){}",
            "async function a(){await=1}",
            "async(a=await b)=>1",
            "function*a(){function yield(){}var yield}",
            "a={get b(c){}}",
            "a={set b(){}}",
            "a={b c}",
            "a={if}",
            "a={__proto__:1,'__proto__':2}",
            "a={get b:1}",
            "import a from 'b'",
            "export default a",
            "enum a",
            "var if",
            "a={}}",
            "@",
            "a?b",
            "a?b:",
            "do a while(b)",
            "async function*a(){for await(b in c);}",
            "/*",
            "v\\u0061r a",
            "class a extends b,c{}",
            "x=>{}()",
            "x=>{}||1",
            "`${a",
            "`${a b}`",
            "a=>{}=1",
            "for(var a of b,c);",
        ] {
            assert!(!good(text), "{text}");
        }
    }
}
