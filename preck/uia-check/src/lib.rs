// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The part of `uia-dump` that needs no Windows: the expected tree of the browser window as a
//! file, and the comparison of that tree with the one UI Automation reports.
//!
//! The file holds names and types, never positions, one control to a line, two spaces of
//! indentation for each level of nesting. A line is the control type that UI Automation reports
//! (`Button`, `Edit`, `ToolBar`…), a space, and the control's name in double quotes:
//!
//! ```text
//! # A line that starts with # is a comment.
//! Window "Preck"
//!   ToolBar "Navigation"
//!     Button "Reload"
//! ```
//!
//! [`compare`] says what differs in words a person can act on: which control, where it stands,
//! what was expected and what was found there, and whether the control lost its name, its type,
//! or both.

/// One control of the tree: what UI Automation calls its type, its name, and the controls in it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Control {
    pub kind: String,
    pub name: String,
    pub children: Vec<Control>,
}

impl Control {
    pub fn new(kind: &str, name: &str, children: Vec<Control>) -> Control {
        Control {
            kind: kind.to_owned(),
            name: name.to_owned(),
            children,
        }
    }

    /// The control as the expected-tree file writes it, without what is in it: `Button "Reload"`.
    pub fn label(&self) -> String {
        format!("{} {}", self.kind, quoted(&self.name))
    }

    fn same_as(&self, other: &Control) -> bool {
        self.kind == other.kind && self.name == other.name
    }
}

fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Reads the expected-tree file. The error says which line is wrong.
pub fn parse(text: &str) -> Result<Control, String> {
    let mut open: Vec<Control> = Vec::new();
    let mut root: Option<Control> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let line = line.trim_end();
        let content = line.trim_start();
        if content.is_empty() || content.starts_with('#') {
            continue;
        }
        let indent = &line[..line.len() - content.len()];
        if indent.contains('\t') || indent.len() % 2 != 0 {
            return Err(format!(
                "line {number}: the indentation must be two spaces for each level"
            ));
        }
        let depth = indent.len() / 2;
        if depth > open.len() {
            return Err(format!(
                "line {number}: this control is nested {} levels deeper than the line before it",
                depth - open.len() + 1
            ));
        }
        let (kind, name) =
            parse_line(content).map_err(|error| format!("line {number}: {error}"))?;
        while open.len() > depth {
            close_one(&mut open, &mut root).map_err(|error| format!("line {number}: {error}"))?;
        }
        if depth == 0 && root.is_some() {
            return Err(format!(
                "line {number}: there is more than one control at the top; the tree has one window"
            ));
        }
        open.push(Control::new(&kind, &name, Vec::new()));
    }
    while !open.is_empty() {
        close_one(&mut open, &mut root)?;
    }
    root.ok_or_else(|| "the file holds no control".to_owned())
}

fn close_one(open: &mut Vec<Control>, root: &mut Option<Control>) -> Result<(), String> {
    let Some(control) = open.pop() else {
        return Ok(());
    };
    match open.last_mut() {
        Some(parent) => parent.children.push(control),
        None if root.is_none() => *root = Some(control),
        None => return Err("there is more than one control at the top".to_owned()),
    }
    Ok(())
}

fn parse_line(content: &str) -> Result<(String, String), String> {
    let (kind, rest) = content
        .split_once(' ')
        .ok_or("expected a control type, a space and the name in double quotes")?;
    if kind.is_empty() || kind.contains('"') {
        return Err("the control type comes first, as `Button`".to_owned());
    }
    let inner = rest
        .trim()
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .ok_or("the name must be in double quotes, as `Button \"Reload\"`")?;
    let mut name = String::new();
    let mut characters = inner.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => match characters.next() {
                Some(escaped @ ('"' | '\\')) => name.push(escaped),
                _ => return Err("in a name only \\\" and \\\\ may follow a backslash".to_owned()),
            },
            '"' => return Err("a double quote inside a name is written \\\"".to_owned()),
            other => name.push(other),
        }
    }
    Ok((kind.to_owned(), name))
}

/// Everything that differs between the expected tree and the actual one, one sentence each, in
/// the order of the tree. Empty if they are the same. A difference names the control and where
/// it stands (`Window "Preck" > ToolBar "Navigation"`).
pub fn compare(expected: &Control, actual: &Control) -> Vec<String> {
    let mut differences = Vec::new();
    if expected.same_as(actual) {
        compare_children(&expected.label(), expected, actual, &mut differences);
    } else {
        differences.push(format!(
            "the window: expected {}, found {}{}",
            expected.label(),
            actual.label(),
            reason(expected, actual)
        ));
    }
    differences
}

/// Why a control is not the one that was expected, for a person who has to find the change.
fn reason(expected: &Control, found: &Control) -> &'static str {
    if found.name.is_empty() && !expected.name.is_empty() {
        if found.kind == expected.kind {
            " (the control has lost its name)"
        } else {
            " (the control has lost its name and its type has changed)"
        }
    } else if found.name == expected.name {
        " (the control's type has changed)"
    } else if found.kind == expected.kind {
        " (the control's name has changed)"
    } else {
        " (another control stands there)"
    }
}

fn compare_children(path: &str, expected: &Control, actual: &Control, out: &mut Vec<String>) {
    let wanted = &expected.children;
    let found = &actual.children;
    let mut taken = vec![false; found.len()];

    // Controls that are the same in type and name, matched in order.
    let matched: Vec<Option<usize>> = wanted
        .iter()
        .map(|control| {
            let place = (0..found.len()).find(|&i| !taken[i] && control.same_as(&found[i]));
            if let Some(i) = place {
                taken[i] = true;
            }
            place
        })
        .collect();

    // What is left over is a control that changed or one that is missing. Pair a missing one
    // with an unexpected one that has its name (its type changed), then with one that has its
    // type (its name changed or was lost), then by position.
    let mut changed: Vec<(usize, usize)> = Vec::new();
    for pass in 0..3 {
        for (index, control) in wanted.iter().enumerate() {
            if matched[index].is_some() || changed.iter().any(|&(w, _)| w == index) {
                continue;
            }
            let candidate = (0..found.len()).find(|&i| {
                !taken[i] &&
                    match pass {
                        0 => control.name == found[i].name,
                        1 => control.kind == found[i].kind,
                        _ => true,
                    }
            });
            if let Some(i) = candidate {
                taken[i] = true;
                changed.push((index, i));
            }
        }
    }

    // In the order of the expected tree: each control that is there, changed, or missing.
    let mut order: Vec<usize> = Vec::new();
    for (index, control) in wanted.iter().enumerate() {
        if let Some(i) = matched[index] {
            order.push(i);
            let here = format!("{path} > {}", control.label());
            compare_children(&here, control, &found[i], out);
        } else if let Some(&(_, i)) = changed.iter().find(|&&(w, _)| w == index) {
            out.push(format!(
                "{path}: expected {}, found {}{}",
                control.label(),
                found[i].label(),
                reason(control, &found[i])
            ));
        } else {
            out.push(format!(
                "{path}: {} is missing (it is in the expected tree and not in the window)",
                control.label()
            ));
        }
    }
    for (i, control) in found.iter().enumerate() {
        if !taken[i] {
            out.push(format!(
                "{path}: {} is new (it is not in the expected tree)",
                control.label()
            ));
        }
    }
    if order.windows(2).any(|pair| pair[0] > pair[1]) {
        let list = |controls: &[Control]| {
            controls
                .iter()
                .map(Control::label)
                .collect::<Vec<_>>()
                .join(", ")
        };
        out.push(format!(
            "{path}: the controls are in another order (a screen reader reads them in this order): \
             expected {}; found {}",
            list(wanted),
            list(found)
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: &str = r#"
# The window as it opens.
Window "Preck"
  Tab "Tabs"
    TabItem "New tab"
  ToolBar "Navigation"
    Button "Back"
    Button "Reload"
    Edit "Address"
  Image "Page"
"#;

    fn window() -> Control {
        parse(WINDOW).expect("the sample parses")
    }

    #[test]
    fn a_file_is_read_into_a_tree() {
        let tree = window();
        assert_eq!(tree.label(), "Window \"Preck\"");
        let kinds: Vec<_> = tree.children.iter().map(Control::label).collect();
        assert_eq!(
            kinds,
            ["Tab \"Tabs\"", "ToolBar \"Navigation\"", "Image \"Page\""]
        );
        assert_eq!(tree.children[1].children.len(), 3);
        assert_eq!(tree.children[1].children[2].label(), "Edit \"Address\"");
    }

    #[test]
    fn the_same_tree_has_no_differences() {
        assert!(compare(&window(), &window()).is_empty());
    }

    #[test]
    fn a_name_with_a_quote_or_a_backslash_is_read_back() {
        let tree = parse("Window \"a \\\"b\\\" \\\\ c\"").unwrap();
        assert_eq!(tree.name, "a \"b\" \\ c");
        assert_eq!(tree.label(), "Window \"a \\\"b\\\" \\\\ c\"");
    }

    #[test]
    fn a_mistake_in_the_file_names_the_line() {
        let cases = [
            ("Window Preck", "line 1: the name must be in double quotes"),
            ("Window", "line 1: expected a control type"),
            (
                "Window \"A\"\n   Button \"B\"",
                "line 2: the indentation must be two spaces",
            ),
            ("Window \"A\"\n\t\tButton \"B\"", "line 2: the indentation"),
            (
                "Window \"A\"\n    Button \"B\"",
                "line 2: this control is nested 2 levels deeper",
            ),
            (
                "Window \"A\"\nWindow \"B\"",
                "line 2: there is more than one control at the top",
            ),
            ("Window \"A\\n\"", "line 1: in a name only"),
            ("# only a comment\n\n", "the file holds no control"),
        ];
        for (text, wanted) in cases {
            let error = parse(text).expect_err(text);
            assert!(error.starts_with(wanted), "{text:?} gave {error:?}");
        }
    }

    fn without_the_name(tree: &mut Control, kind: &str, name: &str) {
        for child in &mut tree.children {
            if child.kind == kind && child.name == name {
                child.name.clear();
            }
            without_the_name(child, kind, name);
        }
    }

    #[test]
    fn a_control_that_lost_its_name_is_named() {
        let mut actual = window();
        without_the_name(&mut actual, "Button", "Reload");
        assert_eq!(
            compare(&window(), &actual),
            [
                "Window \"Preck\" > ToolBar \"Navigation\": expected Button \"Reload\", found \
                 Button \"\" (the control has lost its name)"
            ]
        );
    }

    #[test]
    fn a_control_whose_type_changed_is_named() {
        let mut actual = window();
        actual.children[1].children[2].kind = "Text".to_owned();
        assert_eq!(
            compare(&window(), &actual),
            [
                "Window \"Preck\" > ToolBar \"Navigation\": expected Edit \"Address\", found \
                 Text \"Address\" (the control's type has changed)"
            ]
        );
    }

    #[test]
    fn a_control_that_was_renamed_is_named() {
        let mut actual = window();
        actual.children[1].children[0].name = "Previous".to_owned();
        assert_eq!(
            compare(&window(), &actual),
            [
                "Window \"Preck\" > ToolBar \"Navigation\": expected Button \"Back\", found \
                 Button \"Previous\" (the control's name has changed)"
            ]
        );
    }

    #[test]
    fn a_control_that_is_gone_is_missing_and_one_that_arrived_is_new() {
        let mut actual = window();
        actual.children.remove(2);
        actual.children[0]
            .children
            .push(Control::new("TabItem", "Second", Vec::new()));
        let differences = compare(&window(), &actual);
        assert_eq!(differences.len(), 2, "{differences:?}");
        assert!(
            differences[0]
                .starts_with("Window \"Preck\" > Tab \"Tabs\": TabItem \"Second\" is new"),
            "{differences:?}"
        );
        assert!(
            differences[1].starts_with("Window \"Preck\": Image \"Page\" is missing"),
            "{differences:?}"
        );
    }

    #[test]
    fn the_children_of_a_changed_control_are_not_reported_again() {
        let mut actual = window();
        actual.children[1].name.clear();
        actual.children[1].children.clear();
        assert_eq!(
            compare(&window(), &actual),
            [
                "Window \"Preck\": expected ToolBar \"Navigation\", found ToolBar \"\" (the \
                 control has lost its name)"
            ]
        );
    }

    #[test]
    fn controls_in_another_order_are_reported() {
        let mut actual = window();
        actual.children.swap(0, 2);
        let differences = compare(&window(), &actual);
        assert_eq!(differences.len(), 1, "{differences:?}");
        assert!(
            differences[0].starts_with("Window \"Preck\": the controls are in another order"),
            "{differences:?}"
        );
    }

    #[test]
    fn a_window_that_is_another_window_is_reported_alone() {
        let mut actual = window();
        actual.name = "Other".to_owned();
        assert_eq!(
            compare(&window(), &actual),
            [
                "the window: expected Window \"Preck\", found Window \"Other\" (the control's \
                 name has changed)"
            ]
        );
    }
}
