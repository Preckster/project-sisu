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
//! (`Button`, `Edit`, `ToolBar`…), a space, and the control's name in double quotes. A text field
//! may also say what it holds, after its name, as `value="…"`: the comparison then checks the
//! value as well (issue #118). Caret and selection are not in the file, because they depend on
//! where the keyboard has been; `uia-dump` checks those with commands of its own.
//!
//! ```text
//! # A line that starts with # is a comment.
//! Window "Preck"
//!   ToolBar "Navigation"
//!     Button "Reload"
//!     Edit "Address" value="about:blank"
//! ```
//!
//! [`compare`] says what differs in words a person can act on: which control, where it stands,
//! what was expected and what was found there, and whether the control lost its name, its type,
//! or both.

/// One control of the tree: what UI Automation calls its type, its name, and the controls in it.
/// In a tree that was read from a window, `value` is what the control's Value pattern says, if
/// it has one; in the expected tree, it is what the file says the control must hold, if it says.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Control {
    pub kind: String,
    pub name: String,
    pub value: Option<String>,
    pub children: Vec<Control>,
}

impl Control {
    pub fn new(kind: &str, name: &str, children: Vec<Control>) -> Control {
        Control {
            kind: kind.to_owned(),
            name: name.to_owned(),
            value: None,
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
        let (kind, name, value) =
            parse_line(content).map_err(|error| format!("line {number}: {error}"))?;
        while open.len() > depth {
            close_one(&mut open, &mut root).map_err(|error| format!("line {number}: {error}"))?;
        }
        if depth == 0 && root.is_some() {
            return Err(format!(
                "line {number}: there is more than one control at the top; the tree has one window"
            ));
        }
        let mut control = Control::new(&kind, &name, Vec::new());
        control.value = value;
        open.push(control);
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

/// A control type, a name, and the value the line says the control holds, if it says.
type Line = (String, String, Option<String>);

fn parse_line(content: &str) -> Result<Line, String> {
    let (kind, rest) = content
        .split_once(' ')
        .ok_or("expected a control type, a space and the name in double quotes")?;
    if kind.is_empty() || kind.contains('"') {
        return Err("the control type comes first, as `Button`".to_owned());
    }
    let (name, rest) = read_quoted(rest.trim(), "name")?;
    let rest = rest.trim();
    if rest.is_empty() {
        return Ok((kind.to_owned(), name, None));
    }
    let quoted_value = rest.strip_prefix("value=").ok_or(
        "after the name only `value=\"…\"` may follow, as `Edit \"Address\" value=\"about:blank\"`",
    )?;
    let (value, rest) = read_quoted(quoted_value, "value")?;
    if !rest.trim().is_empty() {
        return Err("nothing may follow the value".to_owned());
    }
    Ok((kind.to_owned(), name, Some(value)))
}

/// Reads a text in double quotes from the start of `text`, and gives what follows it. A double
/// quote or a backslash inside is written with a backslash in front.
fn read_quoted<'a>(text: &'a str, what: &str) -> Result<(String, &'a str), String> {
    let inner = text
        .strip_prefix('"')
        .ok_or_else(|| format!("the {what} must be in double quotes, as `Button \"Reload\"`"))?;
    let mut value = String::new();
    let mut characters = inner.char_indices();
    while let Some((at, character)) = characters.next() {
        match character {
            '\\' => match characters.next() {
                Some((_, escaped @ ('"' | '\\'))) => value.push(escaped),
                _ => {
                    return Err(format!(
                        "in a {what} only \\\" and \\\\ may follow a backslash"
                    ));
                },
            },
            '"' => return Ok((value, &inner[at + 1..])),
            other => value.push(other),
        }
    }
    Err(format!("the closing double quote of the {what} is missing"))
}

/// Whether a control is the group named "Page", which the window hangs the page's own tree from
/// (issue #119). What is below it is Servo's tree of the page, not a control of the window, so
/// the comparison with the expected tree stops there: a Servo change to what a page offers must
/// not turn the check of the window red. The page's tree is checked by `uia-dump`'s other
/// commands.
pub fn is_the_page(kind: &str, name: &str) -> bool {
    kind == "Group" && name == "Page"
}

/// What the automation id of a document of the window's own starts with: the window sets it on
/// the head of each of its own pages, followed by the page's address, as
/// `own-page:about:history` (`OWN_PAGE_ID` in `preck/shell/src/access.rs`, issue #386).
pub const OWN_PAGE_ID: &str = "own-page:";

/// Whether a control below the group `Page` is one of the window's own pages and not the engine's
/// tree: the pages of settings (issue #285), bookmarks (issue #345) and history (issue #358), and
/// every page of the window's own that comes after them. The comparison goes into it, so that the
/// controls of the page are checked as the window's are.
///
/// The window says it by the automation id of the document: `own-page:` and the page's `about:`
/// address. The name does not count: it is the title of the page, and a page of the web may be
/// titled "History", or "Settings", or nothing. The id must be exactly that shape and the
/// control a document. A page of the web does not set such an id; if one did (on Windows an
/// element's `id` is its automation id), its document would be compared with the expected tree
/// and found different, so the check would go red, never green.
pub fn is_own_page(kind: &str, automation_id: &str) -> bool {
    kind == "Document" &&
        automation_id
            .strip_prefix(OWN_PAGE_ID)
            .and_then(|address| address.strip_prefix("about:"))
            .is_some_and(|page| !page.is_empty())
}

/// Everything that differs between the expected tree and the actual one, one sentence each, in
/// the order of the tree. Empty if they are the same. A difference names the control and where
/// it stands (`Window "Preck" > ToolBar "Navigation"`).
pub fn compare(expected: &Control, actual: &Control) -> Vec<String> {
    let mut differences = Vec::new();
    if expected.same_as(actual) {
        compare_value(&expected.label(), expected, actual, &mut differences);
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

/// If the expected control says what it holds, whether the control found holds that.
fn compare_value(path: &str, expected: &Control, actual: &Control, out: &mut Vec<String>) {
    let Some(wanted) = &expected.value else {
        return;
    };
    if actual.value.as_ref() != Some(wanted) {
        let found = match &actual.value {
            Some(value) => format!("the value {}", quoted(value)),
            None => "no value".to_owned(),
        };
        out.push(format!(
            "{path}: expected the value {}, found {found}",
            quoted(wanted)
        ));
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
            compare_value(&here, control, &found[i], out);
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
  Group "Page"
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
            ["Tab \"Tabs\"", "ToolBar \"Navigation\"", "Group \"Page\""]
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
    fn the_group_of_the_page_is_where_the_comparison_stops() {
        assert!(is_the_page("Group", "Page"));
        assert!(!is_the_page("Image", "Page"));
        assert!(!is_the_page("Group", "Pages"));
        assert!(!is_the_page("Group", ""));
    }

    /// The pages of the window's own: the id the window sets on the head of each, the title it
    /// has, and whether the check goes into it. The title is not an input of `is_own_page`,
    /// and that is what the table shows: the same title with and without the id.
    #[test]
    fn a_page_of_the_windows_own_is_told_by_its_id_and_never_by_its_title() {
        let cases = [
            // (type, title, id, goes in)
            ("Document", "Settings", "own-page:about:settings", true),
            ("Document", "Bookmarks", "own-page:about:bookmarks", true),
            ("Document", "History", "own-page:about:history", true),
            // A page the window has not got yet, with a title nobody has listed.
            ("Document", "Downloads", "own-page:about:downloads", true),
            ("Document", "Anything at all", "own-page:about:find", true),
            // An own page whose title is empty is still one.
            ("Document", "", "own-page:about:history", true),
            // A page of the web with the title of an own page, and no id.
            ("Document", "Settings", "", false),
            ("Document", "Bookmarks", "", false),
            ("Document", "History", "", false),
            // A page of the web with no title, and no id.
            ("Document", "", "", false),
            // A page of the web that has an id of its own (an element's `id`).
            ("Document", "History", "main", false),
            ("Document", "History", "history", false),
            ("Document", "Settings", "about:settings", false),
            ("Document", "Settings", "own-page:settings", false),
            ("Document", "Settings", "own-page:", false),
            ("Document", "Settings", "own-page:about:", false),
            ("Document", "Settings", "Own-Page:about:settings", false),
            ("Document", "Settings", " own-page:about:settings", false),
            // Not a document, whatever the id.
            ("Group", "History", "own-page:about:history", false),
            ("Pane", "", "own-page:about:history", false),
        ];
        for (kind, title, id, goes_in) in cases {
            assert_eq!(
                is_own_page(kind, id),
                goes_in,
                "{kind} titled {title:?} with the id {id:?}"
            );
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
            differences[1].starts_with("Window \"Preck\": Group \"Page\" is missing"),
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

    const WITH_A_VALUE: &str = r#"
Window "Preck"
  ToolBar "Navigation"
    Edit "Address" value="about:blank"
"#;

    /// The address field of the sample, as the window reports it.
    fn field_of(tree: &mut Control) -> &mut Control {
        &mut tree.children[0].children[0]
    }

    #[test]
    fn a_value_in_the_file_is_read_with_its_quotes_and_backslashes() {
        let tree = parse(WITH_A_VALUE).unwrap();
        let field = &tree.children[0].children[0];
        assert_eq!(field.label(), "Edit \"Address\"");
        assert_eq!(field.value.as_deref(), Some("about:blank"));
        // The window and the toolbar say nothing about a value.
        assert_eq!(tree.value, None);
        let escaped = parse("Window \"A\" value=\"a \\\"b\\\" \\\\ c\"").unwrap();
        assert_eq!(escaped.value.as_deref(), Some("a \"b\" \\ c"));
        // An empty value is a value: the field must hold nothing.
        assert_eq!(
            parse("Window \"A\" value=\"\"").unwrap().value.as_deref(),
            Some("")
        );
    }

    #[test]
    fn a_mistake_in_a_value_names_the_line() {
        let cases = [
            (
                "Window \"A\" valu=\"x\"",
                "line 1: after the name only `value=",
            ),
            (
                "Window \"A\" value=x",
                "line 1: the value must be in double quotes",
            ),
            (
                "Window \"A\" value=\"x",
                "line 1: the closing double quote of the value",
            ),
            (
                "Window \"A\" value=\"x\" more",
                "line 1: nothing may follow the value",
            ),
            ("Window \"A\" value=\"a\\n\"", "line 1: in a value only"),
        ];
        for (text, wanted) in cases {
            let error = parse(text).expect_err(text);
            assert!(error.starts_with(wanted), "{text:?} gave {error:?}");
        }
    }

    #[test]
    fn a_value_that_is_there_passes_and_one_that_is_not_is_named() {
        let expected = parse(WITH_A_VALUE).unwrap();
        let mut actual = parse(WITH_A_VALUE).unwrap();
        assert!(compare(&expected, &actual).is_empty());

        field_of(&mut actual).value = Some("https://example.org/".to_owned());
        assert_eq!(
            compare(&expected, &actual),
            [
                "Window \"Preck\" > ToolBar \"Navigation\" > Edit \"Address\": expected the value \
                 \"about:blank\", found the value \"https://example.org/\""
            ]
        );

        // A field that reports no value at all, which a screen reader could not read.
        field_of(&mut actual).value = None;
        assert_eq!(
            compare(&expected, &actual),
            [
                "Window \"Preck\" > ToolBar \"Navigation\" > Edit \"Address\": expected the value \
                 \"about:blank\", found no value"
            ]
        );
    }

    #[test]
    fn a_control_that_the_file_gives_no_value_may_have_any() {
        // The file says nothing about the value of the address field: whatever it holds passes.
        let expected = window();
        let mut actual = window();
        actual.children[1].children[2].value = Some("anything".to_owned());
        assert!(compare(&expected, &actual).is_empty());
    }

    /// The expected tree for the window opened on a port that browsers do not connect to
    /// (a page of the window's own, issue #291).
    const FAILED: &str = include_str!("../../shell/uia-expected-tree-failed.txt");
    /// The expected tree for the window opened on an address of a kind it cannot open: the new
    /// tab page and the line under the toolbar (issue #291).
    const LINE: &str = include_str!("../../shell/uia-expected-tree-line.txt");

    #[test]
    fn the_expected_tree_for_a_page_of_the_windows_own_is_read() {
        let tree = parse(FAILED).expect("the file parses");
        assert_eq!(
            tree.label(),
            "Window \"This address cannot be opened - Preck\""
        );
        let kinds: Vec<_> = tree.children.iter().map(Control::label).collect();
        assert_eq!(
            kinds,
            [
                "Tab \"Tabs\"",
                "Pane \"\"",
                "ToolBar \"Navigation\"",
                "Group \"Page\"",
                "Document \"This address cannot be opened\"",
                "StatusBar \"Status\""
            ]
        );
        // The heading names the tab as well (rule NA5), and the address that failed stays in
        // the field.
        assert_eq!(
            tree.children[0].children[0].label(),
            "TabItem \"This address cannot be opened\""
        );
        assert_eq!(
            tree.children[2].children[4].value.as_deref(),
            Some("http://127.0.0.1:25/")
        );
        // The page holds its sentences as text and its one button.
        let page: Vec<_> = tree.children[4]
            .children
            .iter()
            .map(|control| control.kind.as_str())
            .collect();
        assert_eq!(page, ["Text", "Text", "Button"]);
    }

    #[test]
    fn the_expected_tree_for_the_line_is_read() {
        let tree = parse(LINE).expect("the file parses");
        assert_eq!(tree.label(), "Window \"New tab - Preck\"");
        // The line stands between the toolbar and the page.
        let kinds: Vec<_> = tree.children.iter().map(Control::label).collect();
        assert_eq!(
            kinds,
            [
                "Tab \"Tabs\"",
                "Pane \"\"",
                "ToolBar \"Navigation\"",
                "StatusBar \"Message\"",
                "Group \"Page\"",
                "StatusBar \"Status\""
            ]
        );
        let line: Vec<_> = tree.children[3]
            .children
            .iter()
            .map(Control::label)
            .collect();
        assert_eq!(
            line,
            [
                "Text \"This browser cannot open ftp addresses.\"",
                "Button \"Copy the address\"",
                "Button \"Close this message\""
            ]
        );
    }

    #[test]
    fn the_plain_window_does_not_have_the_new_parts() {
        // The window as it opens on about:blank has neither a line nor a page of its own: the
        // file of issue #120 stays as it was.
        let plain = parse(include_str!("../../shell/uia-expected-tree.txt")).expect("parses");
        let all = format!("{plain:?}");
        assert!(!all.contains("Message") && !all.contains("Document"));
    }
}
