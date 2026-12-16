// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The site button: which of its four shapes it has, the number and the words beside it, and the
//! description it gives assistive tools (rules SB2 to SB5 and SA1 of
//! `docs/design/ux/site-button.md`), and the rows of the panel that say what blocking has done
//! (section 5.4).
//!
//! The function [`button`] turns a connection, the state of blocking for this site and the count
//! into what is drawn and said. Every row of the table in section 3.4 is a unit test of it.

use crate::site::Connection;
use crate::strings;

/// The four shapes of the button (section 3.1). They differ in outline, so that they can be told
/// apart when drawn in one colour (rule SB6, `shapes.rs`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Shape {
    /// Blocking is on.
    Shield,
    /// Blocking is off for this site.
    ShieldStruck,
    /// "Not secure", with the words beside it.
    Warning,
    /// A page that is not from a site.
    Page,
}

impl Shape {
    pub const ALL: [Shape; 4] = [
        Shape::Shield,
        Shape::ShieldStruck,
        Shape::Warning,
        Shape::Page,
    ];

    /// What the specification calls the shape in its table.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Shield => "blocking on",
            Shape::ShieldStruck => "blocking off",
            Shape::Warning => "not secure",
            Shape::Page => "plain",
        }
    }
}

/// Whether blocking is working for the page on screen (rule SW1, SW7 and SE6).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Blocking {
    /// The blocker is asked about every request of this page.
    On,
    /// The person turned blocking off for this site.
    OffHere,
    /// Blocking is off for all sites: nothing is blocked, and there is no switch for this site.
    OffEverywhere,
    /// The blocker could not start (rule SE6).
    NotWorking,
}

impl Blocking {
    /// Whether the blocker is asked about the requests of the page.
    pub fn is_on(self) -> bool {
        self == Blocking::On
    }

    /// The word of the specification's tables.
    pub fn name(self) -> &'static str {
        match self {
            Blocking::On => "on",
            Blocking::OffHere => "off for this site",
            Blocking::OffEverywhere => "off for all sites",
            Blocking::NotWorking => "not working",
        }
    }

    /// The sentence about blocking in the button's description (rule SA1), with the count of
    /// requests blocked on this page when blocking is on.
    pub fn sentence(self, count: u32) -> String {
        match self {
            Blocking::On if count > 0 => strings::blocking_is_on_and_blocked(count),
            Blocking::On => strings::DESCRIPTION_BLOCKING_ON.to_owned(),
            Blocking::OffHere => strings::DESCRIPTION_BLOCKING_OFF_HERE.to_owned(),
            Blocking::OffEverywhere => strings::DESCRIPTION_BLOCKING_OFF_EVERYWHERE.to_owned(),
            Blocking::NotWorking => strings::DESCRIPTION_BLOCKING_NOT_WORKING.to_owned(),
        }
    }
}

/// What the button looks like and says.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Button {
    pub shape: Shape,
    /// The number beside the shield: `1` to `99`, then `99+` (rule SB4).
    pub number: Option<String>,
    /// The words beside the shape: "Not secure" (rule SB2).
    pub words: Option<&'static str>,
    /// The description for assistive tools and the tooltip (rule SA1).
    pub description: String,
}

/// The shape the button has until the window says what the page is: the plain one.
impl Default for Button {
    fn default() -> Self {
        Button {
            shape: Shape::Page,
            number: None,
            words: None,
            description: String::new(),
        }
    }
}

/// The number beside the shield (rule SB4). It is shown only when blocking is on, something was
/// blocked on this page, and the words "Not secure" are not beside the shape.
pub fn number(blocking: Blocking, count: u32, words: bool) -> Option<String> {
    if words || !blocking.is_on() || count < 1 {
        return None;
    }
    Some(if count > 99 {
        strings::MORE_THAN_99.to_owned()
    } else {
        count.to_string()
    })
}

/// The button for a page. `blocking` is `None` for a page that is not from a site (rule SB5),
/// which has the plain shape, no number and no words. `count` is how many requests were blocked
/// on this page.
pub fn button(connection: Connection, blocking: Option<Blocking>, count: u32) -> Button {
    let (Some(blocking), true) = (blocking, connection.is_from_a_site()) else {
        return Button {
            shape: Shape::Page,
            number: None,
            words: None,
            description: connection.description(),
        };
    };
    // Rule SB3: when more than one is true, "Not secure" wins, then "Blocking off".
    let shape = if connection.is_not_secure() {
        Shape::Warning
    } else if blocking.is_on() {
        Shape::Shield
    } else {
        Shape::ShieldStruck
    };
    let words = connection.is_not_secure().then_some(strings::NOT_SECURE);
    let description = [connection.description(), blocking.sentence(count)]
        .into_iter()
        .filter(|sentence| !sentence.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Button {
        shape,
        number: number(blocking, count, words.is_some()),
        words,
        description,
    }
}

/// The row under the switch (section 5.4): what it reads, and whether "Show" is beside it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CountRow {
    pub text: String,
    pub show: bool,
}

pub fn count_row(blocking: Blocking, count: u32) -> CountRow {
    match blocking {
        Blocking::On if count > 0 => CountRow {
            text: strings::requests_blocked_on_this_page(count),
            show: true,
        },
        Blocking::On => CountRow {
            text: strings::ROW_NOTHING_BLOCKED.to_owned(),
            show: false,
        },
        Blocking::OffHere => CountRow {
            text: strings::ROW_NOTHING_ON_THIS_SITE.to_owned(),
            show: false,
        },
        Blocking::OffEverywhere => CountRow {
            text: strings::ROW_OFF_EVERYWHERE.to_owned(),
            show: false,
        },
        Blocking::NotWorking => CountRow {
            text: strings::ROW_NOT_WORKING.to_owned(),
            show: false,
        },
    }
}

/// How a page stands to the setting that is now in force, when it was loaded under the other
/// one (rules SW4 and SW5).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Waiting {
    /// Blocking is on now (so the page was loaded with it off), or off now.
    pub now_on: bool,
    /// The page is the answer to a form that was sent, so that it was not reloaded.
    pub form: bool,
}

impl Waiting {
    /// The line the panel shows, and the button beside it (section 5.4).
    pub fn line(self) -> String {
        match (self.form, self.now_on) {
            (true, true) => strings::WAITING_FORM_ON.to_owned(),
            (true, false) => strings::WAITING_FORM_OFF.to_owned(),
            (false, true) => strings::WAITING_NOW_ON.to_owned(),
            (false, false) => strings::WAITING_NOW_OFF.to_owned(),
        }
    }

    /// The words of the button beside the line.
    pub fn button(self) -> &'static str {
        if self.form {
            strings::RELOAD_AND_SEND
        } else {
            strings::RELOAD
        }
    }
}

/// The line for a page that was loaded with blocking `loaded_with_blocking` when it is now
/// `now_on`: none if the two agree. `form` is whether the page is the answer to a form.
pub fn waiting(loaded_with_blocking: bool, now_on: bool, form: bool) -> Option<Waiting> {
    (loaded_with_blocking != now_on).then_some(Waiting { now_on, form })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site::{Tls, site_key};

    /// The rows of the table in section 3.4 of the specification:
    /// number, address, tls, failed, blocking, blocked, then what is drawn and said.
    #[allow(clippy::type_complexity)]
    fn rows() -> Vec<(
        u32,
        &'static str,
        Tls,
        bool,
        Option<Blocking>,
        u32,
        Shape,
        Option<&'static str>,
        Option<&'static str>,
        &'static str,
    )> {
        use Blocking::*;
        use Shape::*;
        let ok = Tls::Checked;
        let none = None;
        vec![
            (
                1,
                "https://example.org/guide/start",
                ok,
                false,
                Some(On),
                0,
                Shield,
                none,
                none,
                "Blocking is on.",
            ),
            (
                2,
                "https://example.org/guide/start",
                ok,
                false,
                Some(On),
                1,
                Shield,
                Some("1"),
                none,
                "Blocking is on. 1 request blocked on this page.",
            ),
            (
                3,
                "https://example.org/guide/start",
                ok,
                false,
                Some(On),
                11,
                Shield,
                Some("11"),
                none,
                "Blocking is on. 11 requests blocked on this page.",
            ),
            (
                4,
                "https://news.example.co.uk/world",
                ok,
                false,
                Some(On),
                140,
                Shield,
                Some("99+"),
                none,
                "Blocking is on. 140 requests blocked on this page.",
            ),
            (
                5,
                "https://shop.example.net/basket",
                ok,
                false,
                Some(OffHere),
                0,
                ShieldStruck,
                none,
                none,
                "Blocking is off for this site.",
            ),
            (
                6,
                "http://example.com/login",
                ok,
                false,
                Some(On),
                3,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection to this site is not encrypted. Blocking is on. 3 requests blocked on this page.",
            ),
            (
                7,
                "http://www.example.net/",
                ok,
                false,
                Some(OffHere),
                0,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection to this site is not encrypted. Blocking is off for this site.",
            ),
            (
                8,
                "https://example.org/",
                Tls::Overridden,
                false,
                Some(On),
                2,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The site's certificate could not be checked. Blocking is on. 2 requests blocked on this page.",
            ),
            (
                9,
                "https://example.org/",
                Tls::Weak,
                false,
                Some(On),
                0,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection is encrypted with an outdated method. Blocking is on.",
            ),
            (
                10,
                "http://192.168.1.1/admin",
                ok,
                false,
                Some(On),
                0,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection to this site is not encrypted. Blocking is on.",
            ),
            (
                11,
                "http://127.0.0.1:8000/",
                ok,
                false,
                Some(On),
                0,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection is not encrypted. This page comes from this computer. Blocking is on.",
            ),
            (
                12,
                "http://localhost:3000/",
                ok,
                false,
                Some(On),
                4,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection is not encrypted. This page comes from this computer. Blocking is on. 4 requests blocked on this page.",
            ),
            (
                13,
                "https://example.org/",
                ok,
                false,
                Some(OffEverywhere),
                0,
                ShieldStruck,
                none,
                none,
                "Blocking is off for all sites.",
            ),
            (
                14,
                "https://example.org/",
                ok,
                false,
                Some(NotWorking),
                0,
                ShieldStruck,
                none,
                none,
                "Blocking is not working.",
            ),
            (
                15,
                "https://example.com.evil.test/login",
                ok,
                false,
                Some(On),
                5,
                Shield,
                Some("5"),
                none,
                "Blocking is on. 5 requests blocked on this page.",
            ),
            (
                16,
                "https://xn--bcher-kva.example/",
                ok,
                false,
                Some(On),
                0,
                Shield,
                none,
                none,
                "Blocking is on.",
            ),
            (
                17,
                "blob:https://example.org/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10",
                ok,
                false,
                Some(On),
                2,
                Shield,
                Some("2"),
                none,
                "Blocking is on. 2 requests blocked on this page.",
            ),
            (
                18,
                "blob:http://example.com/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10",
                ok,
                false,
                Some(On),
                0,
                Warning,
                none,
                Some("Not secure"),
                "Not secure. The connection to this site is not encrypted. Blocking is on.",
            ),
            (
                19,
                "blob:null/3f1c6b1e-8a52-4d0e-9f0b-2f6a1c7d9e10",
                ok,
                false,
                None,
                0,
                Page,
                none,
                none,
                "This page was made by another page.",
            ),
            (
                20,
                "file:///home/ana/notes/draft.html",
                ok,
                false,
                None,
                0,
                Page,
                none,
                none,
                "This page is a file on this computer.",
            ),
            (
                21,
                "about:settings",
                ok,
                false,
                None,
                0,
                Page,
                none,
                none,
                "This page is part of the browser.",
            ),
            (
                22,
                "about:newtab",
                ok,
                false,
                None,
                0,
                Page,
                none,
                none,
                "This page is part of the browser.",
            ),
            (
                23,
                "about:blank",
                ok,
                false,
                None,
                0,
                Page,
                none,
                none,
                "This page is part of the browser.",
            ),
            (
                24,
                "data:text/html,<h1>https://example.com/login</h1>",
                ok,
                false,
                None,
                0,
                Page,
                none,
                none,
                "This page was written into its own address.",
            ),
            (
                25,
                "https://example.org/",
                ok,
                true,
                None,
                0,
                Page,
                none,
                none,
                "This page could not be loaded.",
            ),
        ]
    }

    #[test]
    fn every_row_of_the_table_of_section_3_4() {
        for (number, address, tls, failed, blocking, count, shape, digits, words, description) in
            rows()
        {
            let connection = Connection::of(address, tls, failed);
            // A page that is not from a site has no blocking to speak of, whatever is passed.
            let result = button(connection, blocking, count);
            assert_eq!(result.shape, shape, "row {number}: the shape");
            assert_eq!(result.number.as_deref(), digits, "row {number}: the number");
            assert_eq!(result.words, words, "row {number}: the words");
            assert_eq!(
                result.description, description,
                "row {number}: the description"
            );
            // The page is from a site exactly when it has a kind of connection that is from a
            // site, and then a site key is worked out for it.
            assert_eq!(
                connection.is_from_a_site(),
                blocking.is_some(),
                "row {number}"
            );
            if connection.is_from_a_site() {
                assert!(site_key(address).is_some(), "row {number}");
            }
        }
        assert_eq!(strings::BUTTON_NAME, "Site information");
    }

    #[test]
    fn a_page_that_is_not_from_a_site_is_plain_whatever_blocking_says() {
        let result = button(Connection::File, Some(Blocking::On), 7);
        assert_eq!(result.shape, Shape::Page);
        assert_eq!(result.number, None);
        assert_eq!(result.words, None);
    }

    #[test]
    fn the_four_shapes_are_all_used() {
        for shape in Shape::ALL {
            assert!(
                rows().iter().any(|row| row.6 == shape),
                "no row for {shape:?}"
            );
        }
    }

    #[test]
    fn the_number_is_never_beside_the_words_and_never_zero() {
        assert_eq!(number(Blocking::On, 0, false), None);
        assert_eq!(number(Blocking::On, 99, false).as_deref(), Some("99"));
        assert_eq!(number(Blocking::On, 100, false).as_deref(), Some("99+"));
        assert_eq!(number(Blocking::On, 5, true), None);
        assert_eq!(number(Blocking::OffHere, 5, false), None);
    }

    #[test]
    fn the_row_under_the_switch() {
        let table = [
            (
                Blocking::On,
                0,
                "Nothing blocked on this page so far.",
                false,
            ),
            (Blocking::On, 1, "1 request blocked on this page", true),
            (Blocking::On, 11, "11 requests blocked on this page", true),
            // The interface in English writes a thousand with a comma.
            (
                Blocking::On,
                1204,
                "1,204 requests blocked on this page",
                true,
            ),
            (
                Blocking::OffHere,
                0,
                "Nothing is blocked on this site.",
                false,
            ),
            (
                Blocking::OffEverywhere,
                0,
                "Blocking is turned off for all sites.",
                false,
            ),
            (
                Blocking::NotWorking,
                0,
                "Blocking is not working: its lists could not be loaded.",
                false,
            ),
        ];
        for (blocking, count, text, show) in table {
            let row = count_row(blocking, count);
            assert_eq!(row.text, text, "{blocking:?} {count}");
            assert_eq!(row.show, show, "{blocking:?} {count}");
        }
    }

    #[test]
    fn a_page_loaded_under_the_other_setting_has_its_line() {
        assert_eq!(waiting(true, true, false), None);
        assert_eq!(waiting(false, false, true), None);
        let off = waiting(true, false, false).expect("a line");
        assert_eq!(
            off.line(),
            "This page was loaded with blocking on. Reload it to load what was blocked."
        );
        assert_eq!(off.button(), "Reload");
        let on = waiting(false, true, false).expect("a line");
        assert_eq!(
            on.line(),
            "This page was loaded with blocking off. Reload it to block what it loads."
        );
        let form = waiting(true, false, true).expect("a line");
        assert_eq!(
            form.line(),
            "Blocking is now off for this site. This page was not reloaded, because that would send your form again."
        );
        assert_eq!(form.button(), "Reload and send the form again");
        let form_on = waiting(false, true, true).expect("a line");
        assert_eq!(
            form_on.line(),
            "Blocking is now on for this site. This page was not reloaded, because that would send your form again."
        );
    }

    #[test]
    fn no_sentence_of_the_button_mentions_donations() {
        for connection in Connection::ALL {
            for blocking in [
                Blocking::On,
                Blocking::OffHere,
                Blocking::OffEverywhere,
                Blocking::NotWorking,
            ] {
                let text = button(connection, Some(blocking), 3).description;
                assert!(!text.to_lowercase().contains("donat"), "{text}");
            }
        }
    }
}
