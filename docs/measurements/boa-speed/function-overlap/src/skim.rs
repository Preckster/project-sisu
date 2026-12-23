// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Finds the pairs of braces of a script without a grammar (invention B of `boa-speed.md`).
//!
//! It knows strings, templates, comments and regular expressions. Whether a `/` divides or starts a
//! regular expression it guesses from what came before. `main.rs` holds its answer against the parser's.

/// What the innermost open bracket is.
#[derive(Clone, Copy, PartialEq)]
enum Open {
    /// `(`; the flag: after `if`, `while`, `for` or `with`.
    Paren(bool),
    Bracket,
    /// `{` and its position; the flag: an object literal and not a block.
    Brace(u32, bool),
    /// `${` in a template.
    Substitution,
}

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'\\') || byte >= 0x80
}

/// The pairs of braces as (position of `{`, position of `}`), or `None` if the text does not add up.
pub fn braces(text: &[u8]) -> Option<Vec<(u32, u32)>> {
    let mut pairs = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut at = 0;
    // Whether a `/` that comes now starts a regular expression.
    let mut regexp = true;
    // Whether a `{` that comes now starts an object literal.
    let mut object = false;
    // The last token was `if`, `while`, `for` or `with`.
    let mut control = false;
    let mut dot = false;

    while let Some(&byte) = text.get(at) {
        let start = at;
        at += 1;
        let (was_control, was_dot) = (control, dot);
        match byte {
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            b'/' if text.get(at) == Some(&b'/') => {
                at = line_end(text, at);
                continue;
            },
            b'<' if text[at..].starts_with(b"!--") => {
                at = line_end(text, at);
                continue;
            },
            b'/' if text.get(at) == Some(&b'*') => {
                at += 1;
                while !text.get(at..)?.starts_with(b"*/") {
                    at += 1;
                }
                at += 2;
                continue;
            },
            _ => {},
        }
        control = false;
        dot = false;
        match byte {
            b'"' | b'\'' => {
                while *text.get(at)? != byte {
                    at += 1 + usize::from(text[at] == b'\\');
                }
                at += 1;
                (regexp, object) = (false, false);
            },
            b'`' => {
                at = template(text, at, &mut open)?;
                // After `${` an expression starts.
                let inside = text[at - 1] == b'{';
                (regexp, object) = (inside, inside);
            },
            b'/' if regexp => {
                let mut class = false;
                loop {
                    match *text.get(at)? {
                        b'\\' => at += 1,
                        b'[' => class = true,
                        b']' => class = false,
                        b'/' if !class => break,
                        b'\n' => return None,
                        _ => {},
                    }
                    at += 1;
                }
                at += 1;
                (regexp, object) = (false, false);
            },
            b'(' => {
                open.push(Open::Paren(was_control));
                (regexp, object) = (true, true);
            },
            b'[' => {
                open.push(Open::Bracket);
                (regexp, object) = (true, true);
            },
            b'{' => {
                open.push(Open::Brace(u32::try_from(start).ok()?, object));
                (regexp, object) = (true, false);
            },
            b')' => {
                let Some(Open::Paren(control)) = open.pop() else {
                    return None;
                };
                (regexp, object) = (control, false);
            },
            b']' => {
                if open.pop() != Some(Open::Bracket) {
                    return None;
                }
                (regexp, object) = (false, false);
            },
            b'}' => match open.pop()? {
                Open::Brace(from, literal) => {
                    pairs.push((from, u32::try_from(start).ok()?));
                    (regexp, object) = (!literal, false);
                },
                Open::Substitution => {
                    at = template(text, at, &mut open)?;
                    let inside = text[at - 1] == b'{';
                    (regexp, object) = (inside, inside);
                },
                _ => return None,
            },
            b'0'..=b'9' => {
                while text
                    .get(at)
                    .is_some_and(|byte| is_name(*byte) || *byte == b'.')
                {
                    at += 1;
                }
                (regexp, object) = (false, false);
            },
            _ if is_name(byte) => {
                while text.get(at).is_some_and(|byte| is_name(*byte)) {
                    at += 1;
                }
                (regexp, object) = (false, false);
                if !was_dot {
                    match &text[start..at] {
                        b"if" | b"while" | b"for" | b"with" => control = true,
                        b"return" | b"typeof" | b"instanceof" | b"in" | b"of" | b"new"
                        | b"delete" | b"void" | b"throw" | b"case" | b"yield" | b"await"
                        | b"default" | b"extends" => {
                            (regexp, object) = (true, true);
                        },
                        b"do" | b"else" => regexp = true,
                        _ => {},
                    }
                }
            },
            b'.' => {
                // `...` starts an expression, `.` a name, and `.5` is a number.
                if text[at..].starts_with(b"..") {
                    at += 2;
                    (regexp, object) = (true, true);
                } else if text.get(at).is_some_and(u8::is_ascii_digit) {
                    (regexp, object) = (false, false);
                } else {
                    dot = true;
                    (regexp, object) = (false, false);
                }
            },
            b'+' | b'-' if text.get(at) == Some(&byte) => {
                // `a++ / b`; nothing sensible has a regular expression after `++`.
                at += 1;
                (regexp, object) = (false, true);
            },
            b';' => (regexp, object) = (true, false),
            // A block after `=>`, and mostly after the `:` of a label or a `case`. An object after the `:` of
            // a property or of `?:`, which are far more common.
            b'>' if start > 0 && text[start - 1] == b'=' => (regexp, object) = (true, false),
            _ => (regexp, object) = (true, true),
        }
    }
    open.is_empty().then_some(pairs)
}

fn line_end(text: &[u8], at: usize) -> usize {
    text[at..]
        .iter()
        .position(|byte| matches!(byte, b'\n' | b'\r'))
        .map_or(text.len(), |length| at + length)
}

/// From inside a template to after its end or after its next `${`.
fn template(text: &[u8], mut at: usize, open: &mut Vec<Open>) -> Option<usize> {
    loop {
        match *text.get(at)? {
            b'`' => return Some(at + 1),
            b'\\' => at += 2,
            b'$' if text.get(at + 1) == Some(&b'{') => {
                open.push(Open::Substitution);
                return Some(at + 2);
            },
            _ => at += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::braces;

    #[test]
    fn braces_are_found() {
        for (text, count) in [
            ("function a(){return/}/.test(b)}", 1),
            ("if(a)/}/.test(b);else{}", 1),
            ("a=(b)/c;d={}/e;f=1/2", 1),
            ("a=`}${`{${{}}`}{`;{}", 2),
            ("x.return/2;{}/}/.test('}')", 1),
            ("a=>{};/[/}]/;// }\n/* } */b++/c/d", 1),
            ("a[0]/2/{}.b;'\\'}'", 1),
            ("<!-- }\n{}", 1),
        ] {
            assert_eq!(
                braces(text.as_bytes()).map(|pairs| pairs.len()),
                Some(count),
                "{text}"
            );
        }
        assert_eq!(braces(b"{"), None);
        assert_eq!(braces(b"(}"), None);
        assert_eq!(braces(b"{a{}b}"), Some(vec![(2, 3), (0, 5)]));
    }
}
