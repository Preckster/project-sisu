// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A WOFF font holds its tables compressed with zlib, and the font check unpacks them with the
//! zlib that this crate links for it (issue #1251).

use fonts_traits::FontData;

const WOFF: &[u8] = include_bytes!("../../../../tests/wpt/tests/fonts/Revalia.woff");

fn number(bytes: &[u8], at: usize) -> usize {
    u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
}

/// Where the data of the first compressed table lies, and how long it is.
fn compressed_table() -> (usize, usize) {
    let tables = u16::from_be_bytes(WOFF[12..14].try_into().unwrap()) as usize;
    (0..tables)
        .map(|table| 44 + 20 * table)
        .find(|entry| number(WOFF, entry + 8) < number(WOFF, entry + 12))
        .map(|entry| (number(WOFF, entry + 4), number(WOFF, entry + 8)))
        .expect("the font has a compressed table")
}

#[test]
fn a_woff_font_is_unpacked() {
    let font = FontData::sanitized(WOFF).expect("a good font");
    assert_eq!(font.as_ref()[..4], WOFF[4..8], "the flavour of the font");
}

#[test]
fn a_damaged_woff_font_is_refused() {
    let (start, length) = compressed_table();
    let mut damaged = WOFF.to_vec();
    damaged[start + length / 2..start + length].fill(0xff);
    assert!(FontData::sanitized(&damaged).is_err());
}
