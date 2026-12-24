// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A face that cannot be made, for example of a font whose file may not be read, is left out, and
//! nothing panics (issue #943): the system font service makes every face of a family when it
//! lists it.
//!
//! The failure is the test's own: DirectWrite still made the faces of a font whose file had been
//! deleted, so the test hands in a maker of faces that fails.

#![cfg(target_os = "windows")]

use std::cell::Cell;
use std::path::PathBuf;

use dwrote::{CustomFontCollectionLoaderImpl, Font, FontCollection, FontFace, FontFile};
use fonts::{LocalFontIdentifier, create_face, for_each_variation_in};

fn faces_listed(
    collection: &FontCollection,
    family_name: &str,
    make_face: &dyn Fn(&Font) -> Option<FontFace>,
) -> usize {
    let mut listed = 0;
    for_each_variation_in(collection, family_name, make_face, |_| listed += 1);
    listed
}

#[test]
fn a_face_that_cannot_be_made_is_left_out() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/support/CSSTest/csstest-basic-regular.ttf");
    let file = FontFile::new_from_path(path).expect("a font file");
    let collection = FontCollection::from_loader(CustomFontCollectionLoaderImpl::new(&[file]));
    let descriptor = collection
        .font_family(0)
        .expect("a family")
        .font(0)
        .expect("a font")
        .to_descriptor();
    let family = descriptor.family_name.clone();
    let cannot_be_made = |_: &Font| None;

    // More than the one face of the file: DirectWrite adds simulated bold and oblique faces.
    let all = faces_listed(&collection, &family, &create_face);
    assert!(all > 1, "{all} faces");

    // One face that fails takes only itself off the list.
    let failed = Cell::new(false);
    let all_but_the_first = |font: &Font| {
        if failed.replace(true) {
            create_face(font)
        } else {
            None
        }
    };
    assert_eq!(
        faces_listed(&collection, &family, &all_but_the_first),
        all - 1
    );
    assert_eq!(faces_listed(&collection, &family, &cannot_be_made), 0);

    assert!(
        LocalFontIdentifier::new_in(&collection, descriptor.clone(), &cannot_be_made).is_none()
    );
    let identifier = LocalFontIdentifier::new_in(&collection, descriptor, &create_face)
        .expect("a face that can be made");
    assert!(
        identifier
            .font_data_and_index_in(&collection, &create_face)
            .is_some()
    );
    assert!(
        identifier
            .font_data_and_index_in(&collection, &cannot_be_made)
            .is_none()
    );
}

/// The first process asks for the file of a font when it has `Paint` load it. A font whose file
/// has been taken away since it was listed has no handle, and nothing panics (issue #1183).
#[test]
fn a_font_whose_file_is_taken_away_has_no_handle() {
    let path = std::env::temp_dir().join(format!("preck-font-gone-{}.ttf", std::process::id()));
    std::fs::copy(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/support/CSSTest/csstest-basic-regular.ttf"),
        &path,
    )
    .expect("a copy of a test font");
    let file = FontFile::new_from_path(&path).expect("a font file");
    let collection = FontCollection::from_loader(CustomFontCollectionLoaderImpl::new(&[file]));
    let descriptor = collection
        .font_family(0)
        .expect("a family")
        .font(0)
        .expect("a font")
        .to_descriptor();
    let identifier = LocalFontIdentifier::new_in(&collection, descriptor, &create_face)
        .expect("a face that can be made");
    assert!(
        identifier
            .native_font_handle_in(&collection, &create_face)
            .is_some()
    );
    assert!(
        identifier
            .native_font_handle_in(&collection, &|_| None)
            .is_none()
    );

    std::fs::remove_file(&path).expect("the file is taken away");
    assert!(
        identifier
            .native_font_handle_in(&collection, &create_face)
            .is_none()
    );
}
