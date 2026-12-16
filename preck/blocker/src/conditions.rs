// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The conditions of a list (BK4) and the lines that ask for another file (BK5).
//!
//! The lists of the uBlock Origin project put some rules between `!#if name` and `!#endif`,
//! sometimes with `!#else` between. The matching library takes these lines for comments and the
//! rules on both sides for ordinary rules (`docs/decisions/0005-blocker-library.md` says how that
//! was checked), so the browser works the conditions out before the library sees the list.

/// The names that hold for this browser. A rule after `!#if name` is used only if `name` is here,
/// and a rule after `!#if !name` only if it is not.
///
/// It is empty, as the model of `docs/design/blocker-lists/model/` has it: none of the names the
/// six lists use (`env_firefox`, `env_chromium`, `env_mobile`, `ext_ublock`, `cap_html_filtering`
/// and the like) describes this browser, and a name that holds is a decision for whoever adds the
/// rule kind it stands for (BK3). Add a name here, and to section 5.1 of the document, in the
/// change that needs it.
pub const NAMES_THAT_HOLD: &[&str] = &[];

/// What was left out of a list before the library saw it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Skipped {
    /// Rules (and other lines) under a condition that does not hold, or cannot be read.
    pub under_condition: usize,
    /// Lines of conditions themselves: `!#if`, `!#else`, `!#endif`.
    pub condition_lines: usize,
    /// Lines `!#include`, which are not followed (BK5).
    pub includes: usize,
}

/// Whether a condition holds: `Some(true)`, `Some(false)`, or `None` for one that cannot be read.
/// A condition is read only if it is one name, with or without `!` before it.
pub fn holds(expression: &str) -> Option<bool> {
    let text = expression.trim();
    let (negated, name) = match text.strip_prefix('!') {
        Some(name) => (true, name),
        None => (false, text),
    };
    if name.is_empty() ||
        !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return None;
    }
    Some(NAMES_THAT_HOLD.contains(&name) != negated)
}

/// Returns the list's text without the lines that BK4 and BK5 leave out, and a count of them.
/// Every other line is passed on as it is, comments and rules of kinds this version does not use
/// included: those are the library's to skip (BK2, BK3).
pub fn prepare(text: &str) -> (String, Skipped) {
    let mut kept = String::with_capacity(text.len());
    let mut skipped = Skipped::default();
    // The conditions that are open: `Some(true)` holds, `Some(false)` does not, `None` cannot be
    // read.
    let mut open: Vec<Option<bool>> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(expression) = directive(trimmed, "!#if") {
            open.push(holds(expression));
            skipped.condition_lines += 1;
        } else if directive(trimmed, "!#else").is_some() || trimmed == "!#else" {
            // BK4: neither side of a condition that cannot be read is used.
            if let Some(Some(holding)) = open.last_mut() {
                *holding = !*holding;
            }
            skipped.condition_lines += 1;
        } else if directive(trimmed, "!#endif").is_some() || trimmed == "!#endif" {
            open.pop();
            skipped.condition_lines += 1;
        } else if directive(trimmed, "!#include").is_some() {
            // BK5: a list gives the browser nothing to fetch.
            skipped.includes += 1;
        } else if open.iter().any(|holding| *holding != Some(true)) {
            if !trimmed.is_empty() {
                skipped.under_condition += 1;
            }
        } else {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    (kept, skipped)
}

/// The rest of `line` after the directive `name`, if the line is that directive: the name has to
/// end the line or be followed by white space, so that `!#iffy` is not `!#if`.
fn directive<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(name)?;
    if rest.is_empty() || rest.starts_with(char::is_whitespace) {
        Some(rest)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_does_not_hold() {
        assert_eq!(holds("env_mobile"), Some(false));
        assert_eq!(holds("!env_mobile"), Some(true));
    }

    #[test]
    fn a_condition_that_cannot_be_read() {
        assert_eq!(holds("env_firefox || env_chromium"), None);
        assert_eq!(holds(""), None);
        assert_eq!(holds("!"), None);
        assert_eq!(holds("Env"), None);
    }

    #[test]
    fn rules_under_a_condition_that_does_not_hold_are_left_out() {
        let (kept, skipped) =
            prepare("||a.example^\n!#if env_mobile\n||b.example^\n!#else\n||c.example^\n!#endif\n");
        assert_eq!(kept, "||a.example^\n||c.example^\n");
        assert_eq!(skipped.under_condition, 1);
        assert_eq!(skipped.condition_lines, 3);
    }

    #[test]
    fn neither_side_of_a_condition_that_cannot_be_read_is_used() {
        let (kept, _) =
            prepare("!#if a || b\n||x.example^\n!#else\n||y.example^\n!#endif\n||z.example^\n");
        assert_eq!(kept, "||z.example^\n");
    }

    #[test]
    fn conditions_nest() {
        let (kept, _) = prepare(
            "!#if env_mobile\n!#if !env_mobile\n||x.example^\n!#endif\n||y.example^\n!#else\n||z.example^\n!#endif\n",
        );
        assert_eq!(kept, "||z.example^\n");
    }

    #[test]
    fn a_line_that_asks_for_another_file_is_not_followed() {
        let (kept, skipped) = prepare("!#include another-list.txt\n||a.example^\n");
        assert_eq!(kept, "||a.example^\n");
        assert_eq!(skipped.includes, 1);
    }

    #[test]
    fn a_comment_that_only_begins_like_a_directive_stays() {
        let (kept, skipped) = prepare("!#iffy\n||a.example^\n");
        assert_eq!(kept, "!#iffy\n||a.example^\n");
        assert_eq!(skipped, Skipped::default());
    }

    #[test]
    fn an_endif_with_nothing_open_is_harmless() {
        let (kept, _) = prepare("!#endif\n||a.example^\n");
        assert_eq!(kept, "||a.example^\n");
    }
}
