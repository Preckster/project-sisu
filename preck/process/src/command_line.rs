// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The command line of a child that the Windows lockdown starts itself
//! (`docs/design/process-lockdown-windows.md`).
//!
//! Windows hands a program one string, and the program's start-up code cuts it into arguments.
//! Rust's `Command` writes that string so that the cutting gives back what was put in; a
//! lockdown that makes the process itself has to write it the same way. The rules are those of
//! Microsoft's C run-time library, which Rust's start-up code follows too: an argument in double
//! quotes may hold spaces; inside the quotes `\"` is a quote; and backslashes mean themselves
//! unless a quote follows them, in which case each two of them make one.
//!
//! The text is kept as UTF-16 units, the form in which Windows takes it. Nothing here calls
//! Windows, so the tests run on every system.

use std::io;

const QUOTE: u16 = b'"' as u16;
const BACKSLASH: u16 = b'\\' as u16;
const SPACE: u16 = b' ' as u16;
const TAB: u16 = b'\t' as u16;

/// The command line for `program` and `arguments`, ending in the zero that Windows wants.
///
/// Every argument is put in quotes, needed or not: it is always right, and one rule is easier
/// to check than two. A zero inside the program's name or an argument would cut the line short,
/// so it is an error.
pub(crate) fn command_line(program: &[u16], arguments: &[Vec<u16>]) -> io::Result<Vec<u16>> {
    line(program, arguments, |_| true)
}

/// [`command_line`] with an argument in quotes only where it needs them: when it is empty or
/// holds a space, a tab or a quotation mark. This is what Rust's `Command` writes for a path,
/// and it is for a program that reads its command line itself, as Windows' file manager does.
pub(crate) fn command_line_quoted_as_needed(
    program: &[u16],
    arguments: &[Vec<u16>],
) -> io::Result<Vec<u16>> {
    line(program, arguments, |argument| {
        argument.is_empty() ||
            argument
                .iter()
                .any(|&unit| [SPACE, TAB, QUOTE].contains(&unit))
    })
}

fn line(
    program: &[u16],
    arguments: &[Vec<u16>],
    quoted: impl Fn(&[u16]) -> bool,
) -> io::Result<Vec<u16>> {
    if program.contains(&0) || program.contains(&QUOTE) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the name of the program holds a zero or a quotation mark",
        ));
    }
    // The first part is the program's name, which the start-up code reads by a simpler rule:
    // everything between the quotes, with no backslash meaning anything.
    let mut line = vec![QUOTE];
    line.extend_from_slice(program);
    line.push(QUOTE);
    for argument in arguments {
        if argument.contains(&0) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "an argument holds a zero",
            ));
        }
        line.push(SPACE);
        if quoted(argument) {
            append_argument(&mut line, argument);
        } else {
            line.extend_from_slice(argument);
        }
    }
    line.push(0);
    Ok(line)
}

fn append_argument(line: &mut Vec<u16>, argument: &[u16]) {
    line.push(QUOTE);
    let mut backslashes = 0;
    for &unit in argument {
        if unit == BACKSLASH {
            backslashes += 1;
        } else {
            if unit == QUOTE {
                // Each backslash before a quote is doubled, and one more makes the quote a
                // quote and not the end of the argument. The backslashes themselves are
                // already in the line once.
                line.extend(std::iter::repeat_n(BACKSLASH, backslashes + 1));
            }
            backslashes = 0;
        }
        line.push(unit);
    }
    // Backslashes at the end stand before the closing quote, so they are doubled as well.
    line.extend(std::iter::repeat_n(BACKSLASH, backslashes));
    line.push(QUOTE);
}

#[cfg(test)]
mod tests {
    use super::{command_line, command_line_quoted_as_needed};

    /// The file manager is given `/select,` and a path as Rust's `Command` gave it: in quotes
    /// only if it holds a space.
    #[test]
    fn an_argument_is_quoted_only_where_it_needs_it() {
        let wide = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let line = command_line_quoted_as_needed(
            &wide("e.exe"),
            &[
                wide(r"/select,C:\a\b"),
                wide(r"C:\a b\"),
                wide(""),
                wide("x\ty"),
            ],
        )
        .expect("a line");
        assert_eq!(
            String::from_utf16(&line).expect("text"),
            "\"e.exe\" /select,C:\\a\\b \"C:\\a b\\\\\" \"\" \"x\ty\"\0"
        );
    }

    /// Cut a command line into its arguments by the rules of Microsoft's C run-time library
    /// (the ones in force since its 2008 version), written here from their description and not
    /// taken from the code above.
    fn cut(line: &str) -> Vec<String> {
        let units: Vec<char> = line.chars().collect();
        let mut arguments = Vec::new();
        let mut at = 0;

        // The program's name: up to the closing quote, or up to a space.
        let mut name = String::new();
        if units.first() == Some(&'"') {
            at = 1;
            while at < units.len() && units[at] != '"' {
                name.push(units[at]);
                at += 1;
            }
            at += 1;
        } else {
            while at < units.len() && units[at] != ' ' {
                name.push(units[at]);
                at += 1;
            }
        }
        arguments.push(name);

        loop {
            while at < units.len() && (units[at] == ' ' || units[at] == '\t') {
                at += 1;
            }
            if at >= units.len() {
                return arguments;
            }
            let mut argument = String::new();
            let mut in_quotes = false;
            while at < units.len() {
                let unit = units[at];
                if !in_quotes && (unit == ' ' || unit == '\t') {
                    break;
                }
                if unit == '\\' {
                    let mut backslashes = 0;
                    while at < units.len() && units[at] == '\\' {
                        backslashes += 1;
                        at += 1;
                    }
                    if at < units.len() && units[at] == '"' {
                        argument.extend(std::iter::repeat_n('\\', backslashes / 2));
                        if backslashes % 2 == 1 {
                            argument.push('"');
                            at += 1;
                        }
                    } else {
                        argument.extend(std::iter::repeat_n('\\', backslashes));
                    }
                    continue;
                }
                if unit == '"' {
                    if in_quotes && units.get(at + 1) == Some(&'"') {
                        // Two quotes inside quotes are one quote.
                        argument.push('"');
                        at += 2;
                        continue;
                    }
                    in_quotes = !in_quotes;
                    at += 1;
                    continue;
                }
                argument.push(unit);
                at += 1;
            }
            arguments.push(argument);
        }
    }

    fn line_for(program: &str, arguments: &[&str]) -> String {
        let program: Vec<u16> = program.encode_utf16().collect();
        let arguments: Vec<Vec<u16>> = arguments
            .iter()
            .map(|argument| argument.encode_utf16().collect())
            .collect();
        let line = command_line(&program, &arguments).expect("a command line");
        assert_eq!(line.last(), Some(&0), "the line ends in a zero");
        String::from_utf16(&line[..line.len() - 1]).expect("the line is text")
    }

    #[test]
    fn the_child_of_the_launcher_reads_back_what_it_was_given() {
        let line = line_for(
            r"C:\Program Files\Preck\servoshell.exe",
            &["--content-process", "inherited:1a4,2f0,2f4"],
        );
        assert_eq!(
            line,
            r#""C:\Program Files\Preck\servoshell.exe" "--content-process" "inherited:1a4,2f0,2f4""#
        );
        assert_eq!(
            cut(&line),
            [
                r"C:\Program Files\Preck\servoshell.exe",
                "--content-process",
                "inherited:1a4,2f0,2f4"
            ]
        );
    }

    #[test]
    fn every_argument_comes_back_as_it_went_in() {
        let arguments = [
            "",
            "plain",
            "two words",
            "tab\there",
            r"C:\a directory\",
            r"ends in two\\",
            r#"a "quoted" word"#,
            r#"backslash before a quote: \" and two: \\""#,
            r#"""#,
            r#"\"#,
            r#"\\\"#,
            "Grüße, 日本語",
            "--flag=value with spaces",
        ];
        let line = line_for(r"D:\a\child.exe", &arguments);
        let mut expected = vec![r"D:\a\child.exe"];
        expected.extend(arguments);
        assert_eq!(cut(&line), expected, "{line}");
    }

    #[test]
    fn a_zero_or_a_quote_in_the_wrong_place_is_an_error() {
        let wide = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        assert!(command_line(&wide("a\0b.exe"), &[]).is_err());
        assert!(command_line(&wide("a\"b.exe"), &[]).is_err());
        assert!(command_line(&wide("a.exe"), &[wide("one\0two")]).is_err());
        assert!(command_line(&wide("a.exe"), &[wide("one\"two")]).is_ok());
    }
}
