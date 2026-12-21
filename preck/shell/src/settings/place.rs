// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The place in Settings (issue #373; rules LP1 and LP2 of `docs/design/location.md`, the table of
//! its section 5.4): reading coordinates that a person typed, keeping them with no more than three
//! decimals, refusing what cannot be read, and the place that the window tells the engine.
//!
//! Nothing here is sent anywhere, and nothing here knows Iced or the engine. Everything is read
//! from the text, digit by digit, and never through a number with a binary fraction: a number such
//! as `90.0000000000000001` is beyond 90 although a `f64` cannot tell it from 90, and the fourth
//! decimal of `61.4975` has to round up although `61.4975` is not exactly what a `f64` holds.
//!
//! What is kept is the text as it is shown, for example `61.498, 23.761`. It is what the profile
//! holds under the name `location.place`, what Settings shows, and what the question will show
//! (LQ1); the point that a page is told is read back from it, so that the three cannot differ. A
//! town from the list that is in the build (LP2, issue #374; `towns.rs`) is kept as the name that
//! the list shows it under, for example `Tampere, Finland`, which is told from coordinates by not
//! being two numbers; its point is read back from the list. A name that was typed and not picked
//! is no place.

use super::profile::{Context, Profile};
use super::towns;
use crate::permission::location::{KEPT_DECIMALS, Place};
use crate::strings::location as words;

/// The name of the setting in the profile.
pub const ID: &str = "location.place";

/// How much of a number can be beyond a limit: the latitude lies between -90 and 90, the longitude
/// between -180 and 180.
const LATITUDE_LIMIT: u32 = 90;
const LONGITUDE_LIMIT: u32 = 180;

/// Why a text was not kept as a place (LP2).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// Not two numbers in the form shown: a comma for the decimals, a comma with no space after
    /// it, a space that is not the ordinary one, a sign that is not the minus, anything else.
    NotCoordinates,
    /// The first number is beyond 90 by anything at all.
    LatitudeBeyond,
    /// The second number is beyond 180 by anything at all.
    LongitudeBeyond,
}

impl Refusal {
    /// The line under the field (`place_bad`, `place_beyond`).
    pub fn line(self) -> &'static str {
        match self {
            Refusal::NotCoordinates => words::PLACE_BAD,
            Refusal::LatitudeBeyond | Refusal::LongitudeBeyond => words::PLACE_BEYOND,
        }
    }

    /// What the table of section 5.4 says, for the tests and for a person who reads them.
    pub fn reason(self) -> &'static str {
        match self {
            Refusal::NotCoordinates => "not two numbers in the form shown",
            Refusal::LatitudeBeyond => "the latitude is beyond 90",
            Refusal::LongitudeBeyond => "the longitude is beyond 180",
        }
    }
}

/// Coordinates as they are kept (LP2): the text, which is also how they are shown and told, the
/// two numbers, and how many decimals the coarser of them keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    text: String,
    latitude: f64,
    longitude: f64,
    decimals: u8,
}

impl Kept {
    /// The two numbers as they are kept and shown: `61.498, 23.761`.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// How many decimals the coarser of the two numbers keeps, at most three (LP4).
    pub fn decimals(&self) -> u8 {
        self.decimals
    }

    /// The place that a page that is allowed is told (LP3, LP4).
    pub fn place(&self) -> Place {
        Place::typed(
            self.text.clone(),
            self.latitude,
            self.longitude,
            self.decimals,
        )
    }
}

/// A number as it was typed, taken apart: its sign, its whole part without the zeros before it,
/// and its decimals, as digits.
struct Number {
    negative: bool,
    whole: String,
    fraction: String,
}

/// Takes a number of the form `-?[0-9]+(\.[0-9]+)?` from the start of `text`, and gives what is
/// left. The digits are the ASCII ones: no other writing of a digit is read (a sign that is not
/// the minus, a digit of another script, a plus, an exponent, a point with nothing on one side
/// of it are all left behind, and whatever stands where the rest must begin is then refused).
fn number(text: &str) -> Option<(Number, &str)> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let whole_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    if whole_end == 0 {
        return None;
    }
    let (whole, mut rest) = rest.split_at(whole_end);
    let mut fraction = "";
    if let Some(after) = rest.strip_prefix('.') {
        let end = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        // A point with no digit after it is not part of the number, and is left to be refused.
        if end > 0 {
            let (digits, left) = after.split_at(end);
            fraction = digits;
            rest = left;
        }
    }
    let trimmed = whole.trim_start_matches('0');
    Some((
        Number {
            negative,
            whole: if trimmed.is_empty() {
                "0".to_owned()
            } else {
                trimmed.to_owned()
            },
            fraction: fraction.to_owned(),
        },
        rest,
    ))
}

/// Whether the number is beyond `limit` by anything at all, read from its digits.
fn is_beyond(number: &Number, limit: u32) -> bool {
    let limit_text = limit.to_string();
    match number.whole.len().cmp(&limit_text.len()) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match number.whole.as_str().cmp(limit_text.as_str()) {
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Less => false,
            // Exactly the limit in whole degrees: anything after it, however small, is beyond.
            std::cmp::Ordering::Equal => number.fraction.bytes().any(|digit| digit != b'0'),
        },
    }
}

/// Adds one to the last digit of a number written in digits, carrying.
fn add_one(digits: &mut Vec<u8>) {
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit += 1;
            return;
        }
    }
    digits.insert(0, b'1');
}

/// The number as it is kept: at most [`KEPT_DECIMALS`] decimals, the one after them rounded away
/// from nought when it is a 5 or more, no zero before the first digit, and no minus on a nought.
/// Returns the text and how many decimals it holds.
fn keep(number: &Number) -> (String, u8) {
    let kept = usize::from(KEPT_DECIMALS);
    let fraction = number.fraction.as_bytes();
    let fraction_len = fraction.len().min(kept);
    let mut digits: Vec<u8> = number.whole.bytes().collect();
    digits.extend_from_slice(&fraction[..fraction_len]);
    if fraction.len() > kept && fraction[kept] >= b'5' {
        add_one(&mut digits);
    }
    // A carry can make the whole part longer by one place.
    let (whole, decimals) = digits.split_at(digits.len() - fraction_len);
    let mut text = String::new();
    let is_nought = digits.iter().all(|digit| *digit == b'0');
    if number.negative && !is_nought {
        text.push('-');
    }
    text.push_str(&String::from_utf8_lossy(whole));
    if !decimals.is_empty() {
        text.push('.');
        text.push_str(&String::from_utf8_lossy(decimals));
    }
    (text, u8::try_from(decimals.len()).unwrap_or(KEPT_DECIMALS))
}

/// Reads what was typed as coordinates (LP2, the table of section 5.4): the latitude first, and
/// between the two numbers a comma and one space or more, or spaces alone. Spaces before the first
/// number and after the second are not read. Anything else is refused whole, and nothing is
/// guessed from a half-readable entry.
///
/// # Errors
///
/// The reason that it was refused.
pub fn read(typed: &str) -> Result<Kept, Refusal> {
    let text = typed.trim_matches(' ');
    let (first, rest) = number(text).ok_or(Refusal::NotCoordinates)?;
    let rest = match rest.strip_prefix(',') {
        // A comma has to be followed by a space: "61,5" could be 61.5 or the numbers 61 and 5.
        Some(after) if after.starts_with(' ') => after.trim_start_matches(' '),
        Some(_) => return Err(Refusal::NotCoordinates),
        None if rest.starts_with(' ') => rest.trim_start_matches(' '),
        None => return Err(Refusal::NotCoordinates),
    };
    let (second, rest) = number(rest).ok_or(Refusal::NotCoordinates)?;
    if !rest.is_empty() {
        return Err(Refusal::NotCoordinates);
    }
    if is_beyond(&first, LATITUDE_LIMIT) {
        return Err(Refusal::LatitudeBeyond);
    }
    if is_beyond(&second, LONGITUDE_LIMIT) {
        return Err(Refusal::LongitudeBeyond);
    }
    let (latitude_text, latitude_decimals) = keep(&first);
    let (longitude_text, longitude_decimals) = keep(&second);
    let (Ok(latitude), Ok(longitude)) =
        (latitude_text.parse::<f64>(), longitude_text.parse::<f64>())
    else {
        return Err(Refusal::NotCoordinates);
    };
    Ok(Kept {
        text: format!("{latitude_text}, {longitude_text}"),
        latitude,
        longitude,
        decimals: latitude_decimals.min(longitude_decimals),
    })
}

/// The place that a profile holds, if it holds one that can be read: what the window tells the
/// engine. A value that cannot be read (a file that was written by hand) is no place, and a page
/// is told that no position is available (LP5): nothing is guessed from it.
pub fn place_of(profile: &Profile, context: &Context) -> Option<Place> {
    let stored = profile.in_force(context, ID);
    if let Ok(kept) = read(&stored) {
        return Some(kept.place());
    }
    town_of(&stored)
}

/// The place that a town of the list is: its name as the list shows it, and its point (LP2). A
/// name that is not exactly one of the list's names is no town.
pub fn town_of(shown: &str) -> Option<Place> {
    towns::list()
        .named(shown)
        .map(|town| Place::from_list(town.shown(), town.latitude(), town.longitude()))
}

/// Whether a profile may hold this value for the place: coordinates as they are shown (`read`
/// gives them back unchanged), or the name of a town as the list shows it. Anything else is not
/// kept, so that what is shown is what is kept and what a page is told.
pub fn is_kept(value: &str) -> bool {
    read(value).is_ok_and(|kept| kept.text() == value) || towns::list().named(value).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the table says of a text: the place as it is kept and how accurate it is told to be,
    /// or the reason it is refused.
    fn of(typed: &str) -> Result<(String, f64), &'static str> {
        match read(typed) {
            Ok(kept) => Ok((kept.text().to_owned(), kept.place().accuracy())),
            Err(refusal) => Err(refusal.reason()),
        }
    }

    fn kept(typed: &str, shown: &str, metres: f64) {
        assert_eq!(of(typed), Ok((shown.to_owned(), metres)), "{typed:?}");
    }

    fn refused(typed: &str, reason: &str) {
        assert_eq!(of(typed), Err(reason), "{typed:?}");
    }

    const FORM: &str = "not two numbers in the form shown";
    const LATITUDE: &str = "the latitude is beyond 90";
    const LONGITUDE: &str = "the longitude is beyond 180";

    // ---------- section 5.4: what may be typed (LT1) ----------

    #[test]
    fn what_is_typed_is_kept_and_shown_as_the_table_says() {
        kept("61.4978, 23.7610", "61.498, 23.761", 100.0);
        kept("61.4978 23.7610", "61.498, 23.761", 100.0);
        kept("  61.497,  23.761  ", "61.497, 23.761", 100.0);
        kept("61.50, 23.76", "61.50, 23.76", 788.0);
        kept("61.5, 23.76", "61.5, 23.76", 7872.0);
        kept("61.4978, 24", "61.498, 24", 78_716.0);
        kept("61 24", "61, 24", 78_716.0);
        kept("-33.9249, 18.4241", "-33.925, 18.424", 100.0);
        kept("-12.05, -77.04", "-12.05, -77.04", 788.0);
        kept("64.1, -21.9", "64.1, -21.9", 7872.0);
        kept("061.5, 023.8", "61.5, 23.8", 7872.0);
        kept("-0.0004, -0", "0.000, 0", 78_716.0);
        kept("5, -0.0004", "5, 0.000", 78_716.0);
        kept("0.0005, -0.0005", "0.001, -0.001", 100.0);
        kept("61.4975, 23.7605", "61.498, 23.761", 100.0);
        kept("90, 180", "90, 180", 78_716.0);
        kept("-90.000, -180.0", "-90.000, -180.0", 7872.0);
        kept("89.9995, 179.9995", "90.000, 180.000", 100.0);
    }

    #[test]
    fn a_number_beyond_ninety_or_one_hundred_and_eighty_is_refused_with_the_other_line() {
        refused("90.1, 0", LATITUDE);
        refused("90.0004, 0", LATITUDE);
        refused("0, 180.5", LONGITUDE);
        refused("0, -180.0004", LONGITUDE);
        refused("-91 10", LATITUDE);
        refused("10 -181", LONGITUDE);
        refused("91, 181", LATITUDE);
        // The line is the one that says where the two numbers lie, whichever is beyond.
        assert_eq!(Refusal::LatitudeBeyond.line(), words::PLACE_BEYOND);
        assert_eq!(Refusal::LongitudeBeyond.line(), words::PLACE_BEYOND);
    }

    #[test]
    fn what_cannot_be_read_is_refused_whole_with_the_line_that_shows_the_form() {
        for typed in [
            "61,5",
            "61,4978 23,7610",
            "61,5, 23,8",
            "-33,9 18,4",
            "61.4978,23.7610",
            "61.4978 , 23.7610",
            "61.4978; 23.7610",
            "61.4978\t23.7610",
            "61.4978,\n23.7610",
            "61.4978,\u{a0}23.7610",
            "\u{2212}61.4978, 23.7610",
            "61.4978, 23.7610.",
            "61.4978",
            "61.4978, 23.7610, 100",
            "61.4978 N, 23.7610 E",
            "61°29'52\" 23°45'40\"",
            "Tampere",
            " ",
        ] {
            refused(typed, FORM);
            assert_eq!(
                read(typed).unwrap_err().line(),
                words::PLACE_BAD,
                "{typed:?}"
            );
        }
    }

    #[test]
    fn the_forms_of_a_number_that_are_not_read_are_refused() {
        for typed in [
            "",
            "+61, 24",
            "61, +24",
            ".5, 24",
            "61, .5",
            "61., 24",
            "61, 24.",
            "6e1, 24",
            "61, 2e1",
            "--61, 24",
            "- 61, 24",
            "61-, 24",
            "61.5.5, 24",
            "0x10, 24",
            "NaN, 24",
            "inf, 24",
            "٦١, ٢٤",
            "61 ,24",
            "61,, 24",
            ",61 24",
            "61 24,",
        ] {
            refused(typed, FORM);
        }
        // Spaces after the second number are not read.
        kept("61 24 ", "61, 24", 78_716.0);
    }

    #[test]
    fn a_number_beyond_a_limit_by_less_than_a_binary_fraction_can_hold_is_refused() {
        refused("90.0000000000000000001, 0", LATITUDE);
        refused("0, 180.0000000000000000001", LONGITUDE);
    }

    // ---------- the rest of section 5.4: a sweep of what the pieces make ----------

    /// The ways of writing a number that the sweep tries: a sign or none, a whole number and one
    /// of the endings (none, a point and one to five decimals, a nought, a five in the fourth).
    fn pieces() -> Vec<String> {
        let wholes = ["0", "7", "61", "89", "90", "179", "180", "007"];
        let endings = [
            "", ".5", ".05", ".50", ".005", ".0005", ".4995", ".9995", ".00049", ".49951", ".000",
            ".0", ".12345",
        ];
        let mut all = Vec::new();
        for sign in ["", "-"] {
            for whole in wholes {
                for ending in endings {
                    all.push(format!("{sign}{whole}{ending}"));
                }
            }
        }
        all
    }

    /// What a number is kept as, worked out in whole thousandths, which is another way than the
    /// reader's: the number and the place of its fourth decimal are cut out of the text and the
    /// arithmetic is done on integers.
    fn thousandths(number: &str) -> (bool, u64, usize) {
        let (sign, body) = match number.strip_prefix('-') {
            Some(body) => (true, body),
            None => (false, number),
        };
        let (whole, fraction) = body.split_once('.').unwrap_or((body, ""));
        let digits = |text: &str, length: usize| -> u64 {
            let mut padded = text.to_owned();
            while padded.len() < length {
                padded.push('0');
            }
            padded[..length].parse().unwrap_or(0)
        };
        let mut milli = whole.parse::<u64>().unwrap_or(0) * 1000 + digits(fraction, 3);
        if fraction.len() > 3 && fraction.as_bytes()[3] >= b'5' {
            milli += 1;
        }
        (sign, milli, fraction.len().min(3))
    }

    fn written(sign: bool, milli: u64, decimals: usize) -> String {
        let whole = milli / 1000;
        let fraction = format!("{:03}", milli % 1000);
        let minus = if sign && milli != 0 { "-" } else { "" };
        if decimals == 0 {
            format!("{minus}{whole}")
        } else {
            format!("{minus}{whole}.{}", &fraction[..decimals])
        }
    }

    #[test]
    fn every_piece_is_kept_as_whole_thousandths_say_or_refused_for_the_right_reason() {
        let numbers = pieces();
        let mut worked = 0;
        for latitude in &numbers {
            for longitude in &numbers {
                for between in [", ", " ", ",   ", "  "] {
                    let typed = format!("{latitude}{between}{longitude}");
                    let beyond = |number: &str, limit: u64| {
                        let body = number.trim_start_matches('-');
                        let (whole, fraction) = body.split_once('.').unwrap_or((body, ""));
                        let whole: u64 = whole.parse().unwrap_or(0);
                        whole > limit ||
                            (whole == limit && fraction.bytes().any(|digit| digit != b'0'))
                    };
                    let result = read(&typed);
                    if beyond(latitude, 90) {
                        assert_eq!(result.unwrap_err(), Refusal::LatitudeBeyond, "{typed:?}");
                    } else if beyond(longitude, 180) {
                        assert_eq!(result.unwrap_err(), Refusal::LongitudeBeyond, "{typed:?}");
                    } else {
                        let (lat_sign, lat_milli, lat_decimals) = thousandths(latitude);
                        let (lon_sign, lon_milli, lon_decimals) = thousandths(longitude);
                        let shown = format!(
                            "{}, {}",
                            written(lat_sign, lat_milli, lat_decimals),
                            written(lon_sign, lon_milli, lon_decimals)
                        );
                        let kept = result.unwrap_or_else(|why| panic!("{typed:?}: {why:?}"));
                        assert_eq!(kept.text(), shown, "{typed:?}");
                        assert_eq!(
                            usize::from(kept.decimals()),
                            lat_decimals.min(lon_decimals),
                            "{typed:?}"
                        );
                        // What is kept is read again as itself: the place is told as it is shown.
                        let again = read(kept.text()).expect("what is kept can be read");
                        assert_eq!(again, kept, "{typed:?}");
                        // And no minus on a nought.
                        assert!(!kept.text().contains("-0,") && !kept.text().ends_with(", -0"));
                    }
                    worked += 1;
                }
            }
        }
        assert_eq!(worked, 4 * numbers.len() * numbers.len());
    }

    #[test]
    fn a_wrong_thing_between_or_around_the_numbers_is_refused_for_each_of_them() {
        let numbers = ["5", "-5", "61.4978", "0.5", "-0.0005"];
        for latitude in numbers {
            for longitude in numbers {
                for between in [
                    ";", ",", " ,", "\t", "\n", ", \t", "\u{a0}", ", \u{a0}", " ; ", "/", "|", ":",
                ] {
                    let typed = format!("{latitude}{between}{longitude}");
                    // A comma and a space, in the one order that is read, or spaces, are the only
                    // things that may stand between them.
                    assert_eq!(
                        read(&typed).unwrap_err(),
                        Refusal::NotCoordinates,
                        "{typed:?}"
                    );
                }
                for (before, after) in [
                    ("\t", ""),
                    ("", "\t"),
                    ("\n", ""),
                    ("", "\n"),
                    ("\u{a0}", ""),
                    ("", "\u{a0}"),
                    ("(", ")"),
                    ("", "."),
                    ("", ","),
                    (",", ""),
                ] {
                    let typed = format!("{before}{latitude}, {longitude}{after}");
                    assert_eq!(
                        read(&typed).unwrap_err(),
                        Refusal::NotCoordinates,
                        "{typed:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn spaces_before_and_after_are_not_read_in_any_number() {
        for before in ["", " ", "   "] {
            for after in ["", " ", "   "] {
                let typed = format!("{before}61.4978, 23.761{after}");
                assert_eq!(read(&typed).unwrap().text(), "61.498, 23.761");
            }
        }
    }

    // ---------- what the profile holds ----------

    #[test]
    fn the_place_of_a_profile_is_read_from_what_it_keeps() {
        let context = Context::model();
        let profile = Profile::new(&context);
        assert_eq!(place_of(&profile, &context), None);
        let with = profile.with_own(&[(ID, "61.498, 23.761")]);
        let place = place_of(&with, &context).expect("a place");
        assert_eq!(place.name(), "61.498, 23.761");
        assert_eq!(place.accuracy(), 100.0);
        assert_eq!(place.position().latitude, 61.498);
        assert_eq!(place.position().longitude, 23.761);
    }

    #[test]
    fn a_value_that_a_hand_wrote_and_cannot_be_read_is_no_place() {
        let context = Context::model();
        for stored in ["", "Tampere", "61,5", "91, 0", "61.498;23.761"] {
            let profile = Profile::new(&context).with_own(&[(ID, stored)]);
            assert_eq!(place_of(&profile, &context), None, "{stored:?}");
        }
        // A value with more decimals than are kept is read as it would have been typed.
        let profile = Profile::new(&context).with_own(&[(ID, "61.4978,  23.7610")]);
        assert_eq!(profile.in_force(&context, ID), "61.4978,  23.7610");
        assert_eq!(
            place_of(&profile, &context).map(|place| place.name().to_owned()),
            Some("61.498, 23.761".to_owned())
        );
    }

    // ---------- the place in Settings, as a person works it ----------

    use crate::settings::describe::{Item, Kind as ItemKind, describe};
    use crate::settings::keys::Keymap;
    use crate::settings::page::{Facts, Key, OpenAt, Page, Stop};
    use crate::settings::reset::plan;
    use crate::settings::search::{can_leave, search};
    use crate::settings::tree::{Cat, thing};
    use crate::settings::window;

    fn page_with(profile: Profile, context: Context) -> Page {
        Page::open(
            context,
            Keymap::model(),
            profile,
            Facts::default(),
            OpenAt::Place,
        )
    }

    fn fresh_page() -> Page {
        let context = Context::model();
        let profile = Profile::new(&context);
        page_with(profile, context)
    }

    fn press(page: &mut Page, key: Key) {
        page.press(key);
    }

    fn type_and_press_enter(page: &mut Page, typed: &str) {
        page.type_place(typed);
        press(page, Key::Enter);
    }

    fn texts(page: &Page) -> Vec<String> {
        describe(page)
            .into_iter()
            .filter(|item| {
                matches!(
                    item.kind,
                    ItemKind::Text | ItemKind::Status | ItemKind::Button
                )
            })
            .map(|item| item.name)
            .collect()
    }

    fn item_of<'a>(items: &'a [Item], name: &str) -> &'a Item {
        items
            .iter()
            .find(|item| item.name == name)
            .unwrap_or_else(|| panic!("no item named {name:?}"))
    }

    #[test]
    fn the_place_can_be_opened_from_outside_and_the_keyboard_is_on_it() {
        let page = fresh_page();
        assert_eq!((page.cat, page.focus), (Cat::Privacy, Stop::Thing(ID)));
        assert!(page.stops().contains(&Stop::Thing(ID)));
        assert!(page.placing.is_none());
    }

    /// Issue #472, W6: the window brings the row for the place into view when the label "No
    /// place chosen" opens the page, and the form and the towns that open under the row with it.
    /// `place_group` says which items those are: the row from its name to the last line under it,
    /// and not the row that follows.
    #[test]
    fn the_group_of_the_place_is_its_name_its_button_its_form_and_its_towns() {
        let mut page = fresh_page();
        assert!(page.keyboard_is_on_place());
        let items = describe(&page);
        let (first, last) = crate::settings::describe::place_group(&items).expect("the row");
        assert_eq!(items[first].name, "Your place  No place chosen");
        assert_eq!(items[first + 1].name, words::NO_PLACE_BUTTON);
        // The line under the button is the last: the next row is not in the group.
        assert_eq!(items[last].name, words::SET_PLACE_SAYS);
        assert_ne!(items[last + 1].depth, items[last].depth);
        let closed = last - first;

        press(&mut page, Key::Enter);
        page.type_place("Tamp");
        let items = describe(&page);
        let (opened_first, opened_last) =
            crate::settings::describe::place_group(&items).expect("the row");
        assert_eq!(opened_first, first);
        let names: Vec<&str> = items[opened_first..=opened_last]
            .iter()
            .map(|item| item.name.as_str())
            .collect();
        assert!(names.contains(&words::PLACE_FIELD), "{names:?}");
        assert!(names.contains(&"Tampere, Finland"), "{names:?}");
        assert_eq!(names.last(), Some(&words::SET_PLACE_SAYS), "{names:?}");
        assert!(opened_last - opened_first > closed);
        assert!(!fresh_page_on_general().keyboard_is_on_place());
    }

    fn fresh_page_on_general() -> Page {
        let context = Context::model();
        Page::open(
            context.clone(),
            Keymap::model(),
            Profile::new(&context),
            Facts::default(),
            OpenAt::Menu,
        )
    }

    #[test]
    fn with_no_place_the_row_says_so_and_has_a_button_that_opens_the_field() {
        let mut page = fresh_page();
        let lines = texts(&page);
        assert!(
            lines.contains(&"Your place  No place chosen".to_owned()),
            "{lines:?}"
        );
        assert!(lines.contains(&words::SET_PLACE_SAYS.to_owned()));
        assert!(lines.contains(&words::NO_PLACE_BUTTON.to_owned()));
        press(&mut page, Key::Enter);
        assert!(page.placing.is_some());
        let items = describe(&page);
        assert_eq!(item_of(&items, words::PLACE_FIELD).value, "");
        assert!(
            items
                .iter()
                .any(|item| item.name == words::PLACE_USE && item.kind == ItemKind::Button)
        );
    }

    #[test]
    fn coordinates_that_are_typed_are_kept_as_they_are_shown_and_the_place_is_told_so() {
        let mut page = fresh_page();
        press(&mut page, Key::Enter);
        type_and_press_enter(&mut page, "61.4978, 23.7610");
        assert!(page.placing.is_none());
        assert_eq!(
            page.profile.own.get(ID).map(String::as_str),
            Some("61.498, 23.761")
        );
        assert_eq!(page.revision, 1);
        assert_eq!(page.said, ["Your place is now 61.498, 23.761."]);
        // The keyboard stays on the place, and the row shows what is kept, not what was typed.
        assert_eq!(page.focus, Stop::Thing(ID));
        let lines = texts(&page);
        assert!(
            lines.contains(&"Your place  61.498, 23.761".to_owned()),
            "{lines:?}"
        );
        assert!(lines.contains(&words::PLACE_CHANGE.to_owned()));
        assert!(lines.contains(&"Changed by you".to_owned()));
        // And it is what the engine is given.
        let place = place_of(&page.profile, &page.context).expect("a place");
        assert_eq!(place.accuracy(), 100.0);
        assert_eq!(place.position().latitude, 61.498);
    }

    #[test]
    fn what_cannot_be_read_is_refused_with_its_line_and_nothing_changes() {
        let mut page = fresh_page();
        press(&mut page, Key::Enter);
        for (typed, line) in [
            ("61,5", words::PLACE_BAD),
            ("", words::PLACE_BAD),
            ("61.4978,23.7610", words::PLACE_BAD),
            ("90.1, 0", words::PLACE_BEYOND),
            ("0, -180.0004", words::PLACE_BEYOND),
        ] {
            type_and_press_enter(&mut page, typed);
            let field = page.placing.as_ref().expect("the field stays open");
            assert_eq!(field.bad.as_deref(), Some(line), "{typed:?}");
            assert_eq!(field.text, typed);
            assert!(page.profile.own.is_empty(), "{typed:?}");
            assert_eq!(page.revision, 0);
            // The line is on the page, said as a status, under the field.
            let items = describe(&page);
            let status = item_of(&items, line);
            assert_eq!(status.kind, ItemKind::Status);
        }
        // Typing again takes the line away; Escape closes the field and keeps nothing.
        page.type_place("61.5, 23.8");
        assert!(
            page.placing
                .as_ref()
                .is_some_and(|field| field.bad.is_none())
        );
        press(&mut page, Key::Escape);
        assert!(page.placing.is_none());
        assert!(page.profile.own.is_empty());
    }

    #[test]
    fn the_field_is_open_only_while_the_keyboard_is_on_the_place() {
        let mut page = fresh_page();
        press(&mut page, Key::Enter);
        page.type_place("61.5, 23.8");
        press(&mut page, Key::Tab);
        assert!(page.placing.is_none());
        assert!(page.profile.own.is_empty());
    }

    #[test]
    fn the_place_is_put_back_by_its_own_button_and_by_putting_everything_back() {
        let context = Context::model();
        let profile = Profile::new(&context).with_own(&[(ID, "61.498, 23.761")]);
        let mut page = page_with(profile.clone(), context.clone());
        assert!(page.stops().contains(&Stop::PutBack(ID)));
        page.focus_stop(Stop::PutBack(ID));
        press(&mut page, Key::Enter);
        assert!(page.profile.own.is_empty());
        assert_eq!(page.said, [words::PLACE_GONE]);
        assert_eq!(page.focus, Stop::Thing(ID));
        assert!(texts(&page).contains(&"Your place  No place chosen".to_owned()));

        // Rule ER3 of the settings: putting everything back gives the place its usual value,
        // which is none, and the question says what it was and what it becomes.
        let todo = plan(&context, &profile, false);
        assert_eq!(
            todo.rows,
            ["Your place: \"61.498, 23.761\" becomes \"No place chosen\"."]
        );
        assert!(todo.after.own.is_empty());
        assert_eq!(place_of(&todo.after, &context), None);
    }

    #[test]
    fn the_place_is_found_by_the_words_of_the_issue_and_by_its_own() {
        let keymap = Keymap::model();
        for context in [Context::model(), window::context()] {
            let profile = Profile::new(&context);
            for typed in [
                "location",
                "place",
                "gps",
                "where i am",
                "your place",
                "coordinates",
                "latitude",
                "geolocation",
            ] {
                let found = search(&context, &keymap, &profile, typed);
                assert!(
                    found.found.iter().any(|thing| thing.id == ID),
                    "{typed:?} does not find the place"
                );
            }
        }
    }

    #[test]
    fn the_window_shows_the_place_and_the_row_says_what_leaves_the_computer() {
        let context = window::context();
        assert!(context.build.carries(thing(ID)));
        let profile = Profile::new(&context);
        // The row can send something, so the button of rule EF11 shows it.
        assert!(
            can_leave(&context, &profile)
                .iter()
                .any(|thing| thing.id == ID)
        );
        assert_eq!(thing(ID).leaves, words::SET_LEAVES_PLACE);
        assert_eq!(thing(ID).says, words::SET_PLACE_SAYS);
        assert_eq!(thing(ID).name, words::SET_PLACE_NAME);
        // What the browser sends of its own accord is nothing: the sentence says that sites are
        // told, and that nothing is sent to find it.
        assert!(!thing(ID).sent_by_browser());
        assert!(words::SET_PLACE_SAYS.contains("Nothing is sent to find it"));
        let page = page_with(profile, context);
        assert!(texts(&page).contains(&words::SET_PLACE_SAYS.to_owned()));
    }

    #[test]
    fn the_place_is_shown_in_the_tree_of_the_accessibility_reader_with_a_field_that_is_named() {
        let mut page = fresh_page();
        press(&mut page, Key::Enter);
        page.type_place("61.5, 23.8");
        let items = describe(&page);
        let field = items
            .iter()
            .find(|item| item.kind == ItemKind::Field)
            .expect("a field");
        assert_eq!(field.name, words::PLACE_FIELD);
        assert_eq!(field.value, "61.5, 23.8");
    }

    // ---------- a town from the list of the build (issue #374, rule LP2) ----------

    fn open_field() -> Page {
        let mut page = fresh_page();
        press(&mut page, Key::Enter);
        page
    }

    fn town_buttons(page: &Page) -> Vec<(String, crate::settings::describe::Act)> {
        describe(page)
            .into_iter()
            .filter(|item| matches!(item.act, crate::settings::describe::Act::Town(_)))
            .map(|item| (item.name, item.act))
            .collect()
    }

    #[test]
    fn the_field_is_named_for_a_town_or_coordinates() {
        let page = open_field();
        let items = describe(&page);
        let field = items
            .iter()
            .find(|item| item.kind == ItemKind::Field)
            .expect("a field");
        assert_eq!(field.name, "Town, or coordinates");
        assert_eq!(words::PLACE_FIELD, "Town, or coordinates");
    }

    #[test]
    fn typing_the_beginning_of_a_name_shows_the_towns_that_begin_so_and_picking_one_keeps_it() {
        let mut page = open_field();
        page.type_place("tampe");
        let field = page.placing.as_ref().expect("the field");
        assert!(field.matches.contains(&"Tampere, Finland".to_owned()));
        assert!(field.matches.len() <= crate::settings::towns::MOST_SHOWN);
        assert_eq!(field.chosen, None);
        assert_eq!(field.bad, None);
        // Each town is a button of the page, named as the list shows it.
        let buttons = town_buttons(&page);
        assert_eq!(buttons.len(), field.matches.len());
        assert!(buttons.iter().any(|(name, _)| name == "Tampere, Finland"));

        // Down goes onto the first town, and on, up goes back, and off the first it leaves them.
        press(&mut page, Key::Down);
        assert_eq!(page.placing.as_ref().and_then(|f| f.chosen), Some(0));
        press(&mut page, Key::Down);
        let last = page.placing.as_ref().map_or(0, |f| f.matches.len() - 1);
        assert_eq!(
            page.placing.as_ref().and_then(|f| f.chosen),
            Some(1.min(last))
        );
        press(&mut page, Key::Up);
        press(&mut page, Key::Up);
        assert_eq!(page.placing.as_ref().and_then(|f| f.chosen), None);

        // Typing the whole name leaves one town; Down and Enter pick it.
        page.type_place("Tampere");
        assert_eq!(
            page.placing.as_ref().map(|f| f.matches.clone()),
            Some(vec!["Tampere, Finland".to_owned()])
        );
        press(&mut page, Key::Down);
        press(&mut page, Key::Enter);
        assert!(page.placing.is_none());
        assert_eq!(
            page.profile.own.get(ID).map(String::as_str),
            Some("Tampere, Finland")
        );
        assert_eq!(page.said, ["Your place is now Tampere, Finland."]);
        assert_eq!(page.focus, Stop::Thing(ID));
        assert!(texts(&page).contains(&"Your place  Tampere, Finland".to_owned()));
        // And it is what the engine is given: the point of the list, accurate to 10 km.
        let place = place_of(&page.profile, &page.context).expect("a place");
        assert_eq!(place.name(), "Tampere, Finland");
        assert_eq!(place.accuracy(), 10_000.0);
        assert!((place.position().latitude - 61.5).abs() < 0.1);
        assert!((place.position().longitude - 23.8).abs() < 0.1);
    }

    #[test]
    fn a_name_that_is_typed_and_not_picked_chooses_nothing() {
        let mut page = open_field();
        // Enter on a name puts the arrow keys on the first town and keeps nothing.
        type_and_press_enter(&mut page, "Tampere");
        let field = page.placing.as_ref().expect("the field stays open");
        assert_eq!(field.chosen, Some(0));
        assert_eq!(field.bad, None);
        assert!(page.profile.own.is_empty());
        assert_eq!(page.revision, 0);
        // The whole name, as the list shows it, is no more a place than the beginning of it.
        type_and_press_enter(&mut page, "Tampere, Finland");
        assert!(page.placing.is_some());
        assert!(page.profile.own.is_empty());
        assert!(place_of(&page.profile, &page.context).is_none());
        // Picking is what chooses it.
        press(&mut page, Key::Enter);
        assert!(page.placing.is_none());
        assert_eq!(
            page.profile.own.get(ID).map(String::as_str),
            Some("Tampere, Finland")
        );
    }

    #[test]
    fn a_click_on_a_town_picks_it() {
        let mut page = open_field();
        page.type_place("Lima, Peru");
        assert_eq!(town_buttons(&page).len(), 1);
        page.click_town(0);
        assert!(page.placing.is_none());
        assert_eq!(
            page.profile.own.get(ID).map(String::as_str),
            Some("Lima, Peru")
        );
        // A click on a town that is not there changes nothing.
        let mut page = open_field();
        page.type_place("Lima, Peru");
        page.click_town(3);
        assert!(page.placing.is_some());
        assert!(page.profile.own.is_empty());
    }

    #[test]
    fn with_no_town_that_begins_so_the_line_says_so_and_nothing_is_kept() {
        let mut page = open_field();
        page.type_place("Xqzvk");
        let field = page.placing.as_ref().expect("the field");
        assert!(field.matches.is_empty());
        assert_eq!(field.bad.as_deref(), Some(words::PLACE_NONE_FOUND));
        let items = describe(&page);
        assert_eq!(
            item_of(&items, words::PLACE_NONE_FOUND).kind,
            ItemKind::Status
        );
        assert!(town_buttons(&page).is_empty());
        press(&mut page, Key::Enter);
        assert!(page.profile.own.is_empty());
        assert_eq!(
            page.placing.as_ref().and_then(|f| f.bad.as_deref()),
            Some(words::PLACE_NONE_FOUND)
        );
        // Typing coordinates takes the line away; numbers never bring it.
        page.type_place("61.5, 23.8");
        assert_eq!(page.placing.as_ref().and_then(|f| f.bad.clone()), None);
        page.type_place("61");
        assert_eq!(page.placing.as_ref().and_then(|f| f.bad.clone()), None);
    }

    #[test]
    fn coordinates_are_still_typed_and_kept_with_the_list_in_the_build() {
        let mut page = open_field();
        type_and_press_enter(&mut page, "61.4978, 23.7610");
        assert_eq!(
            page.profile.own.get(ID).map(String::as_str),
            Some("61.498, 23.761")
        );
    }

    #[test]
    fn the_profile_holds_a_town_only_under_its_name_in_the_list() {
        use crate::settings::profile::change;
        let context = Context::model();
        let profile = Profile::new(&context);
        for refused in [
            "Tampere",
            "tampere, finland",
            "Tampere, Finland ",
            "Atlantis, Nowhere",
        ] {
            assert!(!change(&context, &profile, ID, refused).ok, "{refused:?}");
        }
        let kept = change(&context, &profile, ID, "Tampere, Finland");
        assert!(kept.ok);
        assert_eq!(
            place_of(
                &profile.clone().with_own(&[(ID, "Tampere, Finland")]),
                &context
            )
            .map(|place| place.name().to_owned()),
            Some("Tampere, Finland".to_owned())
        );
        // A name that a file written by hand has and the list does not is no place.
        assert!(place_of(&profile.clone().with_own(&[(ID, "Tampere")]), &context).is_none());
        assert!(place_of(&profile.with_own(&[(ID, "Atlantis, Nowhere")]), &context).is_none());
    }

    #[test]
    fn a_town_is_put_back_like_coordinates() {
        let context = Context::model();
        let profile = Profile::new(&context).with_own(&[(ID, "Tampere, Finland")]);
        let todo = plan(&context, &profile, false);
        assert_eq!(
            todo.rows,
            ["Your place: \"Tampere, Finland\" becomes \"No place chosen\"."]
        );
        assert_eq!(place_of(&todo.after, &context), None);
    }
}
