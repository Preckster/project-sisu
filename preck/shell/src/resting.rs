// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The address at rest: what the field shows while it does not have the keyboard, which part of
//! it is strong, and what is cut when it does not fit (rules D3 to D12 of
//! `docs/design/ux/address-field.md`).
//!
//! This is a matter of security, so the site's name comes from one function, [`Site::of`], the
//! same one the site button and its switch use, and every part is asked of the parser (rule D1).
//! The parser gives a host in its `xn--` form and everything after it percent-encoded, so no
//! text of another direction and no look-alike letter can reach the field at rest. Nothing is
//! decoded here.
//!
//! Nothing here knows about Iced or the engine. `resting_view.rs` draws it.

use std::net::Ipv4Addr;

use url::{Position, Url};

use crate::site::Site;

/// The mark of every cut.
const CUT: &str = "…";

/// As much of the end of an address as is ever looked at: no field is this wide.
const LONGEST: usize = 2048;

/// The three pieces that are drawn: the middle one is strong, the two others are dim.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Shown {
    pub before: String,
    pub strong: String,
    pub after: String,
}

/// An address at rest, not yet cut.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Resting {
    /// `blob:`, which is never cut.
    lead: &'static str,
    /// The labels of the host before the site name.
    front: String,
    /// The site name, or what is strong on a page that has none.
    name: String,
    /// The dot after the name, if the host was written with one, and the port. Never cut.
    port: String,
    /// The path, the query and the fragment. Cut first.
    rest: String,
    /// A `file:` address is cut in the middle (D12.5).
    file: bool,
    /// The strong piece is drawn in the regular face: a page of our own has no site name to
    /// tell apart from the rest.
    regular: bool,
}

/// Whether the field shows its resting form: not while it has the keyboard, and not while it
/// holds text that was typed and not sent, which must not be drawn as if it were the address of
/// a page (rule D15).
pub fn rests(has_keyboard: bool, edited: bool, address: &str) -> bool {
    !has_keyboard && !edited && !address.is_empty()
}

/// What the field shows at rest for the address `address`. Text that is not an address is shown
/// as it is, with nothing strong.
pub fn resting(address: &str) -> Resting {
    let plain = |text: &str| Resting {
        rest: text.to_owned(),
        ..Resting::default()
    };
    let Ok(url) = Url::parse(address.trim()) else {
        return plain(address);
    };
    match url.scheme() {
        // D4: no scheme. D3: the user name is not one of the parts that are asked for.
        "http" | "https" => of_a_site(&url, address).unwrap_or_else(|| plain(url.as_str())),
        // D11.
        "about" => Resting {
            name: url.as_str().to_owned(),
            regular: true,
            ..Resting::default()
        },
        "data" => Resting {
            name: "data:".to_owned(),
            rest: format!("{},{CUT}", media_type(url.path())),
            ..Resting::default()
        },
        "blob" => {
            // `Site::of` answers for a maker that is a site and for no other.
            let maker = Url::parse(url.path()).ok();
            match maker.and_then(|maker| of_a_site(&maker, address)) {
                Some(maker) => Resting {
                    lead: "blob:",
                    rest: format!("/{CUT}"),
                    ..maker
                },
                None => Resting {
                    name: "blob:".to_owned(),
                    rest: CUT.to_owned(),
                    ..Resting::default()
                },
            }
        },
        "file" => Resting {
            rest: url.as_str().to_owned(),
            file: true,
            ..Resting::default()
        },
        _ => plain(url.as_str()),
    }
}

/// An `http:` or `https:` address: the host whole and in lower case (D5), the site name in it
/// (D7), the port if it is not the usual one (D8), and what follows (D9).
fn of_a_site(url: &Url, address: &str) -> Option<Resting> {
    let site = Site::of(url.as_str()).or_else(|| Site::of(address))?;
    let bare = site.host.trim_end_matches('.');
    let name = site.name.trim_end_matches('.');
    // The name is the end of the host. If it ever were not, the whole host is shown dim rather
    // than a name that is not in it.
    let front = bare.strip_suffix(name)?;
    let mut port = site.host[bare.len()..].to_owned();
    if let Some(number) = url.port() {
        port.push_str(&format!(":{number}"));
    }
    let rest = &url[Position::BeforePath..];
    Some(Resting {
        front: front.to_owned(),
        name: name.to_owned(),
        port,
        rest: if rest == "/" { "" } else { rest }.to_owned(),
        ..Resting::default()
    })
}

/// The media type of a `data:` address, if it is one and nothing else: the text before the comma
/// is written by whoever made the address, and could spell out another site's address.
fn media_type(path: &str) -> &str {
    let kind = path.split([',', ';']).next().unwrap_or_default();
    let token = |part: &str| {
        !part.is_empty() &&
            part.chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    };
    match kind.split_once('/') {
        Some((main, sub)) if kind.len() <= 40 && token(main) && token(sub) => kind,
        _ => "",
    }
}

/// The largest `n` in `0..count` for which `fits(n)`, where what fits for one `n` fits for every
/// smaller one.
fn largest(count: usize, mut fits: impl FnMut(usize) -> bool) -> Option<usize> {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if fits(middle) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low.checked_sub(1)
}

/// The first `count` characters.
fn start(text: &str, count: usize) -> &str {
    text.char_indices()
        .nth(count)
        .map_or(text, |(at, _)| &text[..at])
}

/// The last `count` characters.
fn end(text: &str, count: usize) -> &str {
    let skip = text.chars().count().saturating_sub(count);
    &text[start(text, skip).len()..]
}

/// `text` with its middle left out, `keep` characters kept.
fn middle_cut(text: &str, keep: usize) -> String {
    format!(
        "{}{CUT}{}",
        start(text, keep.div_ceil(2)),
        end(text, keep / 2)
    )
}

impl Resting {
    /// Whether the strong piece is drawn in the regular face. It keeps the strong colour.
    pub fn is_regular(&self) -> bool {
        self.regular
    }

    /// The whole resting form.
    pub fn whole(&self) -> Shown {
        Shown {
            before: format!("{}{}", self.lead, self.front),
            strong: self.name.clone(),
            after: format!("{}{}", self.port, start(&self.rest, LONGEST)),
        }
    }

    /// The resting form as far as it fits (D12): the end is cut first, then the labels in front
    /// of the site name, and only then the site name, in its middle. `fits` says whether what it
    /// is given fits in the field.
    pub fn cut(&self, fits: impl Fn(&Shown) -> bool) -> Shown {
        let whole = self.whole();
        if fits(&whole) {
            return whole;
        }
        if self.file {
            return self.cut_file(fits);
        }
        // D12.1: the end. At least the slash and the mark stay, or else the next step.
        let rest = start(&self.rest, LONGEST);
        let ending = |count: usize| Shown {
            after: format!("{}{}{CUT}", self.port, start(rest, count)),
            ..whole.clone()
        };
        let length = rest.chars().count();
        if length > 1 &&
            let Some(count) = largest(length - 1, |count| fits(&ending(count + 1)))
        {
            return ending(count + 1);
        }
        // D12.2: whole labels from the front of the host.
        let labels: Vec<&str> = self.front.split_inclusive('.').collect();
        let fronted = |from: usize| Shown {
            before: format!("{}{CUT}{}", self.lead, labels[from..].concat()),
            strong: self.name.clone(),
            after: self.port.clone(),
        };
        for from in 1..=labels.len() {
            let shown = fronted(from);
            if fits(&shown) {
                return shown;
            }
        }
        let before = if labels.is_empty() {
            self.lead.to_owned()
        } else {
            format!("{}{CUT}", self.lead)
        };
        let name_alone = Shown {
            before: before.clone(),
            strong: self.name.clone(),
            after: self.port.clone(),
        };
        if fits(&name_alone) {
            return name_alone;
        }
        // D12.4: the first label of the name, in its middle. A numeric address has no label that
        // says more than another, so it is cut in its own middle.
        let numeric = self.name.starts_with('[') || self.name.parse::<Ipv4Addr>().is_ok();
        let (first, suffix) = match self.name.find('.') {
            Some(dot) if !numeric => self.name.split_at(dot),
            _ => (self.name.as_str(), ""),
        };
        let named = |keep: usize| Shown {
            before: before.clone(),
            strong: format!("{}{suffix}", middle_cut(first, keep)),
            after: self.port.clone(),
        };
        let keep = largest(first.chars().count(), |keep| fits(&named(keep))).unwrap_or(0);
        named(keep.max(2))
    }

    /// D12.5: a `file:` address keeps `file:///` and the name of the file.
    fn cut_file(&self, fits: impl Fn(&Shown) -> bool) -> Shown {
        let shown = |after: String| Shown {
            after,
            ..Shown::default()
        };
        let lead = start(&self.rest, "file:///".len());
        let path = &self.rest[lead.len()..];
        let slash = path.trim_end_matches('/').rfind('/').unwrap_or(0);
        let (folders, file) = path.split_at(slash);
        let folders = start(folders, LONGEST);
        let kept = |count: usize| shown(format!("{lead}{}{CUT}{file}", start(folders, count)));
        if let Some(count) = largest(folders.chars().count(), |count| fits(&kept(count))) {
            return kept(count);
        }
        let named = |keep: usize| shown(format!("{lead}{}", middle_cut(file, keep)));
        let keep = largest(file.chars().count(), |keep| fits(&named(keep))).unwrap_or(0);
        named(keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whole(address: &str) -> (String, String, String) {
        let shown = resting(address).whole();
        (shown.before, shown.strong, shown.after)
    }

    fn parts(before: &str, strong: &str, after: &str) -> (String, String, String) {
        (before.into(), strong.into(), after.into())
    }

    /// Cut to a field that holds `width` characters.
    fn cut(address: &str, width: usize) -> String {
        let shown = resting(address).cut(|shown| {
            [&shown.before, &shown.strong, &shown.after]
                .iter()
                .map(|part| part.chars().count())
                .sum::<usize>() <=
                width
        });
        format!("{}[{}]{}", shown.before, shown.strong, shown.after)
    }

    #[test]
    fn typed_text_and_a_field_with_the_keyboard_do_not_rest() {
        assert!(rests(false, false, "https://example.org/"));
        assert!(!rests(true, false, "https://example.org/"));
        assert!(!rests(false, true, "https://example.org/"));
        assert!(!rests(false, false, ""));
    }

    #[test]
    fn no_scheme_and_the_site_name_is_the_strong_part() {
        for (address, before, strong, after) in [
            (
                "https://example.org/guide/start",
                "",
                "example.org",
                "/guide/start",
            ),
            ("https://www.Example.CO.uk/", "www.", "example.co.uk", ""),
            ("https://example.org:8443/x", "", "example.org", ":8443/x"),
            ("http://example.com/", "", "example.com", ""),
            ("https://ana.github.io/?q=1", "", "ana.github.io", "/?q=1"),
            ("https://example.org./a", "", "example.org", "./a"),
            ("http://localhost:8000/", "", "localhost", ":8000"),
            ("http://3232235777/", "", "192.168.1.1", ""),
            ("https://[2001:db8::1]:8443/", "", "[2001:db8::1]", ":8443"),
        ] {
            assert_eq!(whole(address), parts(before, strong, after), "{address}");
        }
    }

    #[test]
    fn an_address_made_to_mislead_still_has_the_true_site_strong() {
        for (address, before, strong, after) in [
            // A long subdomain that begins like another site.
            (
                "https://example.com.evil.test/login",
                "example.com.",
                "evil.test",
                "/login",
            ),
            (
                "https://www.example.com.account.security.session.login.evil.test/signin",
                "www.example.com.account.security.session.login.",
                "evil.test",
                "/signin",
            ),
            // A user name, and a password, before the `@`: neither is shown (D3).
            ("https://example.com@evil.test/", "", "evil.test", ""),
            (
                "https://example.com:443@evil.test/account",
                "",
                "evil.test",
                "/account",
            ),
            (
                "https://example.com%2Flogin@evil.test/",
                "",
                "evil.test",
                "",
            ),
            // Another address in the path is dim.
            (
                "https://evil.test/https://example.com/login",
                "",
                "evil.test",
                "/https://example.com/login",
            ),
            // Text from right to left, and the mark that turns text round, stay coded.
            (
                "https://evil.test/\u{202e}moc.elpmaxe",
                "",
                "evil.test",
                "/%E2%80%AEmoc.elpmaxe",
            ),
            (
                "https://evil.test/שלום/example.com",
                "",
                "evil.test",
                "/%D7%A9%D7%9C%D7%95%D7%9D/example.com",
            ),
            // A host in other letters is shown coded, with its true suffix.
            ("https://שלום.example/", "", "xn--9dbne9b.example", ""),
            ("https://аррӏе.com/", "", "xn--80ak6aa92e.com", ""),
            // A backslash is a slash to the parser, so the host ends before it.
            (
                "https://evil.test\\@example.com/",
                "",
                "evil.test",
                "/@example.com/",
            ),
        ] {
            assert_eq!(whole(address), parts(before, strong, after), "{address}");
        }
    }

    #[test]
    fn a_public_suffix_in_coded_letters_is_still_a_suffix() {
        // `公司.cn` is a public suffix: the name under it is the label before both.
        assert_eq!(
            whole("https://www.shop.公司.cn/"),
            parts("www.", "shop.xn--55qx5d.cn", "")
        );
    }

    #[test]
    fn other_kinds_of_address() {
        for (address, before, strong, after) in [
            ("about:settings", "", "about:settings", ""),
            (
                "data:text/html,<h1>https://example.com/login</h1>",
                "",
                "data:",
                "text/html,…",
            ),
            ("data:https://example.com/login,x", "", "data:", ",…"),
            (
                "blob:https://www.example.org/3f1c6b1e",
                "blob:www.",
                "example.org",
                "/…",
            ),
            ("blob:null/3f1c6b1e", "", "blob:", "…"),
            // Only a site makes a blob: the host in any other address is not shown as one.
            ("blob:ftp://bank.example.com/3f1c6b1e", "", "blob:", "…"),
            ("file:///home/ana/a.html", "", "", "file:///home/ana/a.html"),
            ("not an address", "", "", "not an address"),
        ] {
            assert_eq!(whole(address), parts(before, strong, after), "{address}");
        }
    }

    #[test]
    fn the_end_is_cut_first_and_the_name_stays_whole() {
        let address = "https://shop.example.org/catalogue/garden?colour=green";
        assert_eq!(cut(address, 30), "shop.[example.org]/catalogue/ga…");
        // The slash and the mark are the least of what follows the port.
        assert_eq!(cut(address, 18), "shop.[example.org]/…");
        assert_eq!(cut(address, 17), "…[example.org]");
    }

    #[test]
    fn then_labels_go_from_the_front_never_the_end() {
        let address = "https://example.com.account.session.login.evil.test/signin";
        assert_eq!(cut(address, 24), "…session.login.[evil.test]");
        assert_eq!(cut(address, 12), "…[evil.test]");
        let long = "https://www.example.com.evil.test:8443/";
        assert_eq!(cut(long, 20), "…com.[evil.test]:8443");
    }

    #[test]
    fn a_site_name_alone_too_long_is_cut_in_its_middle() {
        let address = "https://not-really-examplecorp-secure-account-verification-centre.com/";
        assert_eq!(cut(address, 30), "[not-really-ex…ation-centre.com]");
    }

    #[test]
    fn a_file_keeps_its_scheme_and_its_name() {
        let address = "file:///home/ana/notes/2026/address-field/drafts/second/draft.html";
        assert_eq!(cut(address, 30), "[]file:///home/ana/n…/draft.html");
    }

    #[test]
    fn every_width_keeps_the_end_of_the_host() {
        let address = "https://example.com.account.session.login.evil.test/signin?x=1";
        for width in 10..80 {
            let shown = cut(address, width);
            assert!(shown.contains("[evil.test]"), "{width}: {shown}");
        }
    }
}
