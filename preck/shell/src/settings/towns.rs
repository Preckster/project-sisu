// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The list of towns that a place can be picked from (issue #374; rule LP2 of
//! `docs/design/location.md`).
//!
//! The list is the file `preck/shell/data/towns/towns.tsv`, which is data from GeoNames under the
//! Creative Commons Attribution 4.0 International licence and not our work; `README.md` beside it
//! says where it is from and what was changed, and the licence page of this program carries the
//! credit (`etc/about.hbs`). Its bytes are inside the program: nothing is fetched by the build or
//! by the browser, and finding a town reads this memory and sends nothing to anybody (rule LO2,
//! test LT2).
//!
//! A town is shown as `name, country`; where two towns of one country have the same name each is
//! shown as `name, region, country`, so that no two rows read alike (the tests hold the list to
//! it). What is kept in the profile for a town from the list is that shown name, and the point is
//! read back from the list, so that everybody who chose the same town is told the same point
//! (rule LP3).

use std::collections::HashMap;
use std::sync::OnceLock;

/// The list, as the file has it.
const LIST: &str = include_str!("../../data/towns/towns.tsv");

/// How many towns the search gives at most: the largest that fit.
pub const MOST_SHOWN: usize = 8;

/// A town of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Town {
    shown: String,
    /// The shown name with capital letters and marks on letters taken away, for the search.
    folded: String,
    latitude: f64,
    longitude: f64,
}

impl Town {
    /// The name that the town is shown and kept under: the town and the country, with the region
    /// between them where the town and the country do not tell it from another.
    pub fn shown(&self) -> &str {
        &self.shown
    }

    /// The point that the list has for the town.
    pub fn latitude(&self) -> f64 {
        self.latitude
    }

    pub fn longitude(&self) -> f64 {
        self.longitude
    }
}

/// The towns, the largest first.
pub struct Towns {
    list: Vec<Town>,
    by_name: HashMap<String, usize>,
}

/// The list of the build, read once.
pub fn list() -> &'static Towns {
    static TOWNS: OnceLock<Towns> = OnceLock::new();
    TOWNS.get_or_init(|| Towns::read(LIST))
}

/// What a letter is searched as: its small form, without the mark that a letter of the Latin
/// script may carry, so that "zurich" finds "Zürich". A letter that is not of the Latin script is
/// searched as it is, in its small form.
fn fold(letter: char, into: &mut String) {
    match letter {
        // The marks that stand on their own (a letter that was written in two parts).
        '\u{300}'..='\u{36f}' => {},
        'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' | '\u{1ea0}'..='\u{1eb7}' => into.push('a'),
        'æ' => into.push_str("ae"),
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => into.push('c'),
        'ď' | 'đ' | 'ð' => into.push('d'),
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | '\u{1eb8}'..='\u{1ec7}' => into.push('e'),
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => into.push('g'),
        'ĥ' | 'ħ' => into.push('h'),
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | '\u{1ec8}'..='\u{1ecb}' => into.push('i'),
        'ĵ' => into.push('j'),
        'ķ' => into.push('k'),
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => into.push('l'),
        'ñ' | 'ń' | 'ņ' | 'ň' => into.push('n'),
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | '\u{1ecc}'..='\u{1ee3}' => into.push('o'),
        'œ' => into.push_str("oe"),
        'ŕ' | 'ŗ' | 'ř' => into.push('r'),
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => into.push('s'),
        'ß' => into.push_str("ss"),
        'ţ' | 'ť' | 'ŧ' | 'ț' => into.push('t'),
        'þ' => into.push_str("th"),
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | '\u{1ee4}'..='\u{1ef1}' => {
            into.push('u')
        },
        'ŵ' => into.push('w'),
        'ý' | 'ÿ' | 'ŷ' | '\u{1ef2}'..='\u{1ef9}' => into.push('y'),
        'ź' | 'ż' | 'ž' => into.push('z'),
        other => into.extend(other.to_lowercase()),
    }
}

/// A text as it is searched: small letters, no marks on the letters of the Latin script, and one
/// space for each run of spaces.
pub fn folded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        // A capital letter is made small first, so that "Ü" and "ü" are the same.
        for small in letter.to_lowercase() {
            fold(small, &mut out);
        }
    }
    let mut spaced = String::with_capacity(out.len());
    let mut after_space = false;
    for letter in out.trim().chars() {
        if letter == ' ' {
            if !after_space {
                spaced.push(' ');
            }
            after_space = true;
        } else {
            spaced.push(letter);
            after_space = false;
        }
    }
    spaced
}

/// One row of the file: the name, the country, the region (which may be empty), the latitude and
/// the longitude.
struct Row<'a> {
    name: &'a str,
    country: &'a str,
    region: &'a str,
    latitude: f64,
    longitude: f64,
}

impl<'a> Row<'a> {
    fn read(line: &'a str) -> Option<Row<'a>> {
        let mut columns = line.split('\t');
        let name = columns.next()?;
        let country = columns.next()?;
        let region = columns.next()?;
        let latitude = columns.next()?.parse().ok()?;
        let longitude = columns.next()?.parse().ok()?;
        if columns.next().is_some() || name.is_empty() || country.is_empty() {
            return None;
        }
        Some(Row {
            name,
            country,
            region,
            latitude,
            longitude,
        })
    }
}

impl Towns {
    /// Reads the file: lines that begin with `#` are comments, and every other line is a row.
    /// A line that cannot be read is not a town (the tests hold the file to having none).
    fn read(text: &str) -> Towns {
        let rows: Vec<Row> = text
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
            .filter_map(Row::read)
            .collect();
        // How many towns of a country have each name, with capital letters taken as small ones:
        // where more than one, the region is added.
        let mut same: HashMap<(String, &str), usize> = HashMap::new();
        for row in &rows {
            *same
                .entry((row.name.to_lowercase(), row.country))
                .or_default() += 1;
        }
        let mut list = Vec::with_capacity(rows.len());
        let mut by_name = HashMap::with_capacity(rows.len());
        for row in &rows {
            let several = same[&(row.name.to_lowercase(), row.country)] > 1;
            let shown = if several && !row.region.is_empty() {
                format!("{}, {}, {}", row.name, row.region, row.country)
            } else {
                format!("{}, {}", row.name, row.country)
            };
            by_name.insert(shown.clone(), list.len());
            list.push(Town {
                folded: folded(&shown),
                shown,
                latitude: row.latitude,
                longitude: row.longitude,
            });
        }
        Towns { list, by_name }
    }

    /// How many towns the list has.
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Every town, the largest first.
    pub fn all(&self) -> &[Town] {
        &self.list
    }

    /// The towns whose names begin as `typed` does, the largest first, at most `most` of them
    /// (rule LP2: found by typing the beginning of a name). Capital letters and the marks on
    /// letters do not matter, and neither does how many spaces stand between words. Nothing
    /// typed finds nothing. Nothing leaves the computer: this reads the list in memory.
    pub fn find(&self, typed: &str, most: usize) -> Vec<&Town> {
        let wanted = folded(typed);
        if wanted.is_empty() {
            return Vec::new();
        }
        self.list
            .iter()
            .filter(|town| town.folded.starts_with(&wanted))
            .take(most)
            .collect()
    }

    /// The town that is shown under exactly this name (a name that is typed and not picked is
    /// not a town; rule LP2).
    pub fn named(&self, shown: &str) -> Option<&Town> {
        self.by_name.get(shown).map(|at| &self.list[*at])
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn names(found: &[&Town]) -> Vec<String> {
        found.iter().map(|town| town.shown().to_owned()).collect()
    }

    #[test]
    fn the_file_holds_nothing_but_comments_and_rows_that_can_be_read() {
        let mut rows = 0;
        for (number, line) in LIST.lines().enumerate() {
            if line.starts_with('#') {
                continue;
            }
            assert!(Row::read(line).is_some(), "line {}: {line:?}", number + 1);
            rows += 1;
        }
        assert_eq!(rows, list().len());
        assert!(!list().is_empty());
        // The first line is the credit that the licence asks for, in the file itself.
        let first = LIST.lines().next().expect("a first line");
        assert!(
            first.starts_with("# Towns: data from GeoNames (https://www.geonames.org/), changed.")
        );
        assert!(first.contains("Creative Commons Attribution 4.0 International"));
        assert!(first.contains("https://creativecommons.org/licenses/by/4.0/"));
        assert!(first.ends_with("see README.md beside this file."));
    }

    #[test]
    fn the_list_is_a_list_of_towns_of_the_world() {
        // The size of the list is in README.md beside it, and the figures must agree.
        assert_eq!(list().len(), 31_721);
        let countries: HashSet<&str> = LIST
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(Row::read)
            .map(|row| row.country)
            .collect();
        assert_eq!(countries.len(), 244);
        for town in list().all() {
            assert!(
                (-90.0..=90.0).contains(&town.latitude()),
                "{}",
                town.shown()
            );
            assert!(
                (-180.0..=180.0).contains(&town.longitude()),
                "{}",
                town.shown()
            );
        }
    }

    /// Rule LP2: no two rows read alike, with a region added where a name and a country are not
    /// enough, and the list says it of itself: every shown name is found under exactly one town.
    #[test]
    fn no_two_rows_read_alike() {
        let mut exact = HashSet::new();
        let mut small = HashSet::new();
        for town in list().all() {
            assert!(exact.insert(town.shown()), "{}", town.shown());
            assert!(
                small.insert(town.shown().to_lowercase()),
                "{} reads like another with capital letters taken as small ones",
                town.shown()
            );
            assert!(
                folded(town.shown()) == town.folded,
                "{}: the folded name is the same text each time",
                town.shown()
            );
        }
        assert_eq!(list().by_name.len(), list().len());
        for town in list().all() {
            assert_eq!(list().named(town.shown()), Some(town));
        }
    }

    #[test]
    fn a_region_is_added_where_a_name_and_a_country_are_not_enough_and_only_there() {
        let list = list();
        // Several towns are called Springfield in the United States.
        let springfields: Vec<String> = list
            .all()
            .iter()
            .filter(|town| town.shown().starts_with("Springfield, "))
            .map(|town| town.shown().to_owned())
            .collect();
        assert!(springfields.len() > 5, "{springfields:?}");
        assert!(
            springfields
                .iter()
                .all(|name| name.ends_with(", United States") && name.matches(", ").count() == 2),
            "{springfields:?}"
        );
        assert!(list.named("Springfield, Illinois, United States").is_some());
        assert!(list.named("Springfield, United States").is_none());
        // One town of its name in its country has no region.
        assert!(list.named("Tampere, Finland").is_some());
        assert!(list.named("Tampere, Pirkanmaa, Finland").is_none());
        assert!(list.named("Lima, Peru").is_some());
        assert!(list.named("Lima, United States").is_some());
    }

    #[test]
    fn a_town_has_the_point_that_the_list_gives_for_it() {
        let tampere = list().named("Tampere, Finland").expect("Tampere");
        assert!((tampere.latitude() - 61.5).abs() < 0.1);
        assert!((tampere.longitude() - 23.8).abs() < 0.1);
        let lima = list().named("Lima, Peru").expect("Lima");
        assert!((lima.latitude() - -12.05).abs() < 0.1);
        assert!((lima.longitude() - -77.03).abs() < 0.1);
        let cape_town = list().named("Cape Town, South Africa").expect("Cape Town");
        assert!(cape_town.latitude() < -33.0 && cape_town.longitude() > 18.0);
    }

    #[test]
    fn the_search_is_by_the_beginning_of_a_name() {
        let list = list();
        assert_eq!(names(&list.find("Tampere", 8)), ["Tampere, Finland"]);
        assert_eq!(names(&list.find("tampere, fin", 8)), ["Tampere, Finland"]);
        // Not the middle of a name.
        assert!(list.find("pere, finland", 8).is_empty());
        assert!(list.find("Finland", 8).is_empty());
        // Nothing typed, or only spaces, finds nothing; so does a name that is not there.
        assert!(list.find("", 8).is_empty());
        assert!(list.find("   ", 8).is_empty());
        assert!(list.find("Xqzvk", 8).is_empty());
        // The beginning of a name finds the larger towns first, and no more than asked.
        let found = list.find("S", 5);
        assert_eq!(found.len(), 5);
        assert!(found.iter().all(|town| town.shown().starts_with('S')));
        let more = list.find("S", 8);
        assert_eq!(names(&more)[..5], names(&found)[..]);
        // Each of the towns of one name is found by it, with its region.
        let springfields = list.find("Springfield", 50);
        assert!(springfields.len() > 5);
        assert!(
            springfields
                .iter()
                .any(|town| town.shown() == "Springfield, Illinois, United States")
        );
    }

    #[test]
    fn capital_letters_marks_and_spaces_do_not_matter_to_the_search() {
        let list = list();
        for typed in ["TAMPERE", "tampere", "  Tampere  ", "tampere,  finland"] {
            assert_eq!(
                names(&list.find(typed, 8)),
                ["Tampere, Finland"],
                "{typed:?}"
            );
        }
        let zurich = list.find("zurich", 8);
        assert!(
            zurich
                .iter()
                .any(|town| town.shown() == "Zürich, Switzerland"),
            "{:?}",
            names(&zurich)
        );
        assert!(
            list.find("zürich", 8)
                .iter()
                .any(|town| town.shown() == "Zürich, Switzerland")
        );
        assert!(
            list.find("sao paulo", 8)
                .iter()
                .any(|town| town.shown() == "São Paulo, Brazil")
        );
    }

    #[test]
    fn the_name_that_is_kept_is_exactly_the_name_that_is_shown() {
        let list = list();
        assert!(list.named("Tampere, Finland").is_some());
        // A name that is typed and not picked chooses nothing (rule LP2).
        for typed in [
            "Tampere",
            "tampere, finland",
            "Tampere, Finland ",
            " Tampere, Finland",
            "Tampere,Finland",
            "",
            "61.498, 23.761",
        ] {
            assert!(list.named(typed).is_none(), "{typed:?}");
        }
    }

    #[test]
    fn the_marks_on_letters_are_taken_away_and_nothing_else_is_changed() {
        assert_eq!(folded("Zürich, Switzerland"), "zurich, switzerland");
        assert_eq!(folded("Łódź"), "lodz");
        assert_eq!(folded("Hà Nội"), "ha noi");
        assert_eq!(folded("Ålesund"), "alesund");
        assert_eq!(folded("Straße"), "strasse");
        assert_eq!(folded("Reykjavík"), "reykjavik");
        assert_eq!(folded("Cluj-Napoca"), "cluj-napoca");
        assert_eq!(folded("ТОКИО"), "токио");
        assert_eq!(folded("e\u{301}"), "e");
        assert_eq!(folded("  a   b  "), "a b");
        assert_eq!(folded(""), "");
    }

    /// The names of the list never hold a tab or a line break, which would break a row, and no
    /// shown name begins or ends with a space.
    #[test]
    fn a_shown_name_is_one_line_with_no_space_at_either_end() {
        for town in list().all() {
            let name = town.shown();
            assert!(!name.contains(['\t', '\n', '\r']), "{name:?}");
            assert_eq!(name.trim(), name);
        }
    }
}
