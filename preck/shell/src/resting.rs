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
    /// The path, the query and the fragment. Cut first. Of a `file:` or `about:` address: what
    /// comes before the query.
    rest: String,
    /// The query and the fragment of a `file:` or `about:` address.
    tail: String,
    /// A `file:` address is cut in the middle (D12.5).
    file: bool,
    /// A page of our own, which is cut at its end and nowhere else (D12.6). Its strong piece is
    /// drawn in the regular face: it has no site name to tell apart from the rest.
    about: bool,
}

/// Whether the field shows its resting form: not while it has the keyboard, and not while it
/// holds text that was typed and not sent, which must not be drawn as if it were the address of
/// a page (rule D15).
pub fn rests(has_keyboard: bool, edited: bool, address: &str) -> bool {
    !has_keyboard && !edited && !address.is_empty()
}

/// Words that are no address, to be cut at their end as an address is.
pub fn plain(words: &str) -> Resting {
    Resting {
        rest: words.to_owned(),
        ..Resting::default()
    }
}

/// What the field shows at rest for the address `address`. Text that is not an address is shown
/// as it is, with nothing strong.
pub fn resting(address: &str) -> Resting {
    let Ok(url) = Url::parse(address.trim()) else {
        return plain(address);
    };
    match url.scheme() {
        // D4: no scheme. D3: the user name is not one of the parts that are asked for.
        "http" | "https" => of_a_site(&url, address).unwrap_or_else(|| plain(url.as_str())),
        // D11.
        "about" => Resting {
            name: start(&url[..Position::AfterPath], LONGEST).to_owned(),
            rest: url[Position::AfterPath..].to_owned(),
            about: true,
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
            rest: url[..Position::AfterPath].to_owned(),
            tail: url[Position::AfterPath..].to_owned(),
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
        self.about
    }

    /// The whole resting form.
    pub fn whole(&self) -> Shown {
        Shown {
            before: format!("{}{}", self.lead, self.front),
            strong: self.name.clone(),
            after: format!(
                "{}{}{}",
                self.port,
                start(&self.rest, LONGEST),
                start(&self.tail, LONGEST)
            ),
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
        if self.about {
            return self.cut_about(fits);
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
        if first.chars().count() > 2 && fits(&named(2)) {
            let keep = largest(first.chars().count(), |keep| fits(&named(keep))).unwrap_or(0);
            return named(keep.max(2));
        }
        // The suffix alone is wider than the field: the name is cut as one, so that its end is
        // still seen and the cut is marked.
        let as_one = |keep: usize| Shown {
            before: before.clone(),
            strong: middle_cut(&self.name, keep),
            after: self.port.clone(),
        };
        let keep = largest(self.name.chars().count(), |keep| fits(&as_one(keep))).unwrap_or(0);
        if keep >= 2 {
            return as_one(keep);
        }
        self.cut_narrowest(fits)
    }

    /// The end of D12.4: not even the name's two ends and the port fit. Nothing is left to be
    /// clipped without a mark, which would turn `:8188` into `:818`. The front of the name goes,
    /// then the port is cut, with the mark, and the end of the name goes last.
    fn cut_narrowest(&self, fits: impl Fn(&Shown) -> bool) -> Shown {
        let last = format!("{CUT}{}", end(&self.name, 1));
        let shown = |after: String| Shown {
            before: self.lead.to_owned(),
            strong: last.clone(),
            after,
        };
        let port_whole = shown(self.port.clone());
        if fits(&port_whole) {
            return port_whole;
        }
        for count in (0..self.port.chars().count()).rev() {
            let port_cut = shown(format!("{}{CUT}", start(&self.port, count)));
            if fits(&port_cut) {
                return port_cut;
            }
        }
        Shown {
            before: format!("{}{CUT}", self.lead),
            ..Shown::default()
        }
    }

    /// D12.6: an `about:` address is cut at its end only, and always begins with `about:`.
    /// Whoever wrote it chose every letter after that, so no part of it may stand for the rest.
    fn cut_about(&self, fits: impl Fn(&Shown) -> bool) -> Shown {
        let rest = start(&self.rest, LONGEST);
        let name = self.name.chars().count();
        let ending = |count: usize| {
            if count < name {
                Shown {
                    strong: format!("{}{CUT}", start(&self.name, count)),
                    ..Shown::default()
                }
            } else {
                Shown {
                    strong: self.name.clone(),
                    after: format!("{}{CUT}", start(rest, count - name)),
                    ..Shown::default()
                }
            }
        };
        let least = "about:".len();
        let total = name + rest.chars().count();
        let kept = largest(total, |count| fits(&ending(count.max(least))));
        ending(kept.unwrap_or(0).max(least))
    }

    /// D12.5: a `file:` address keeps `file:///` and the name of the file. The query and the
    /// fragment are no part of that name, so they are cut before it is.
    fn cut_file(&self, fits: impl Fn(&Shown) -> bool) -> Shown {
        let shown = |after: String| Shown {
            after,
            ..Shown::default()
        };
        let tail = start(&self.tail, LONGEST);
        let tailed = |count: usize| shown(format!("{}{}{CUT}", self.rest, start(tail, count)));
        if let Some(count) = largest(tail.chars().count(), |count| fits(&tailed(count))) {
            return tailed(count);
        }
        let mark = if tail.is_empty() { "" } else { CUT };
        // A file on another machine has two slashes, and the machine's name is one of the
        // folders, so that it is never shown short without the mark.
        let slashes = if self.rest.starts_with("file:///") {
            "file:///"
        } else {
            "file://"
        };
        let lead = start(&self.rest, slashes.len());
        let path = &self.rest[lead.len()..];
        let slash = path.trim_end_matches('/').rfind('/').unwrap_or(0);
        let (folders, file) = path.split_at(slash);
        let folders = start(folders, LONGEST);
        let kept = |count: usize| {
            let folders = start(folders, count);
            shown(format!("{lead}{folders}{CUT}{file}{mark}"))
        };
        if let Some(count) = largest(folders.chars().count(), |count| fits(&kept(count))) {
            return kept(count);
        }
        let gone = if folders.is_empty() { "" } else { CUT };
        let named = |keep: usize| shown(format!("{lead}{gone}{}{mark}", middle_cut(file, keep)));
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
    fn a_suffix_wider_than_the_field_still_shows_its_end_and_the_mark() {
        let address = format!("http://{}.{}end/", "a".repeat(24), "x".repeat(57));
        for width in 8..80 {
            let shown = drawn(&address, width);
            assert!(shown.chars().count() <= width, "{width}: {shown}");
            assert!(shown.contains(CUT), "{width}: {shown}");
            assert!(shown.ends_with("end"), "{width}: {shown}");
        }
    }

    #[test]
    fn a_port_is_whole_or_marked_as_cut_at_every_width() {
        let address = "http://localhost:8188/";
        for (width, shown) in [
            (14, "[localhost]:8188"),
            (13, "[loca…ost]:8188"),
            (8, "[l…t]:8188"),
            (7, "[…t]:8188"),
            (6, "[…t]:81…"),
            (5, "[…t]:8…"),
            (4, "[…t]:…"),
            (3, "[…t]…"),
            (2, "…[]"),
            (1, "…[]"),
        ] {
            assert_eq!(cut(address, width), shown, "{width}");
        }
        // Without a port the end of the name stays as long as there is room for it.
        assert_eq!(cut("http://localhost/", 3), "[l…t]");
        assert_eq!(cut("http://localhost/", 2), "[…t]");
        // Labels in front of the name, and the dot after it.
        assert_eq!(cut("https://www.example.org.:8188/a", 8), "[…g].:8188");
    }

    #[test]
    fn a_very_long_name_keeps_its_end_and_the_port_at_the_narrowest_widths() {
        let name = format!("{}end", "a".repeat(60));
        for (address, last) in [
            (format!("http://{name}:65535/"), "d"),
            (format!("http://www.{name}.test:65535/path"), "t"),
        ] {
            for width in 1..40 {
                let shown = drawn(&address, width);
                assert!(shown.chars().count() <= width, "{width}: {shown}");
                assert!(shown.contains(CUT), "{width}: {shown}");
                let port_whole = shown.ends_with(":65535");
                let port_cut = shown
                    .rsplit_once(last)
                    .and_then(|(_, after)| after.strip_suffix(CUT))
                    .is_some_and(|kept| ":65535".starts_with(kept));
                assert!(width < 3 || port_whole || port_cut, "{width}: {shown}");
                // Two marks at most, the last letter of the name and the whole port.
                assert!(width < 9 || port_whole, "{width}: {shown}");
            }
        }
    }

    #[test]
    fn a_file_keeps_its_scheme_and_its_name() {
        let address = "file:///home/ana/notes/2026/address-field/drafts/second/draft.html";
        assert_eq!(cut(address, 30), "[]file:///home/ana/n…/draft.html");
    }

    /// What is drawn at `width`, as one text.
    fn drawn(address: &str, width: usize) -> String {
        cut(address, width).replace(['[', ']'], "")
    }

    /// Whether `shown` is the beginning of `whole`, with the mark of a cut or without.
    fn cut_at_the_end_only(shown: &str, whole: &str) -> bool {
        whole.starts_with(shown.strip_suffix(CUT).unwrap_or(shown))
    }

    #[test]
    fn a_page_of_ours_is_cut_at_its_end_only() {
        let x = "x".repeat(60);
        for address in [
            format!("about:blank#{x}.example.com/login?{}", "y".repeat(200)),
            format!("about:blank#{x}.example.com/login"),
            format!("about:{x}.example.com/login"),
            format!("about:blank?{x}.example.com/login"),
        ] {
            for width in 7..140 {
                let shown = drawn(&address, width);
                assert!(shown.starts_with("about:"), "{width}: {shown}");
                assert!(shown.chars().count() <= width, "{width}: {shown}");
                assert!(cut_at_the_end_only(&shown, &address), "{width}: {shown}");
            }
        }
        assert_eq!(cut("about:blank#abcdefgh", 16), "[about:blank]#abc…");
        assert_eq!(cut("about:blank", 9), "[about:bl…]");
        assert_eq!(cut("about:blank", 2), "[about:…]");
    }

    #[test]
    fn the_query_and_fragment_of_a_page_of_ours_are_dim() {
        assert_eq!(whole("about:blank?a#b"), parts("", "about:blank", "?a#b"));
    }

    #[test]
    fn a_blob_is_never_cut_into_another_site() {
        let x = "x".repeat(60);
        for address in [
            format!("blob:https://{x}.evil.test/example.com"),
            "blob:null/example.com".to_owned(),
            format!("blob:ftp://{x}.example.com/login"),
        ] {
            for width in 24..100 {
                let shown = drawn(&address, width);
                assert!(shown.starts_with("blob:"), "{width}: {shown}");
                assert!(!shown.contains("example.com"), "{width}: {shown}");
                assert!(shown.chars().count() <= width, "{width}: {shown}");
            }
        }
    }

    #[test]
    fn data_and_a_viewed_source_are_cut_at_their_end_only() {
        let x = "x".repeat(60);
        let source = format!("view-source:https://{x}.example.com/login");
        let data = format!("data:text/html,{x}.example.com/login");
        for width in 24..100 {
            let shown = drawn(&source, width);
            assert!(cut_at_the_end_only(&shown, &source), "{width}: {shown}");
            assert!(shown.starts_with("view-source:"), "{width}: {shown}");
            assert!(shown.chars().count() <= width, "{width}: {shown}");
            assert_eq!(drawn(&data, width), "data:text/html,…", "{width}");
        }
        assert_eq!(drawn(&data, 9), "data:tex…");
    }

    #[test]
    fn a_fragment_is_never_taken_for_the_name_of_a_file() {
        let address = "file:///home/ana/notes/draft.html#/a/b.example.com/login";
        assert_eq!(
            cut(address, 48),
            "[]file:///home/ana/notes/draft.html#/a/b.example.…"
        );
        assert_eq!(cut(address, 30), "[]file:///home/ana/…/draft.html…");
        assert_eq!(cut(address, 20), "[]file:///…/draf…html…");
        let query = "file:///draft.html?/x.example.com";
        assert_eq!(cut(query, 22), "[]file:///draft.html?/x…");
    }

    #[test]
    fn a_file_on_another_machine_never_shows_part_of_its_name_without_the_mark() {
        let address = "file://bank.example.com/share/a-long-name-of-a-file.html";
        for width in 12..56 {
            let shown = drawn(address, width);
            assert!(shown.starts_with("file://"), "{width}: {shown}");
            assert!(shown.contains(CUT), "{width}: {shown}");
            let host = shown["file://".len()..].split(['/', '…']).next().unwrap();
            assert!(
                host == "bank.example.com" || shown.contains(&format!("{host}{CUT}")),
                "{width}: {shown}"
            );
        }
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
