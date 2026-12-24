// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A font that Windows lists and whose file cannot be opened is left out, and nothing panics
//! (issue #943): the system font service makes every face of a family when it lists it.
//!
//! The font is a copy of a test font in a collection of the test's own, and the copy is deleted
//! before its face is made.

#![cfg(target_os = "windows")]

use std::path::{Path, PathBuf};

use dwrote::{CustomFontCollectionLoaderImpl, FontCollection, FontDescriptor, FontFile};
use fonts::{LocalFontIdentifier, for_each_variation_in};

/// A collection that holds only a copy of the test font at `path`.
fn collection_of_a_copy(path: &Path) -> (FontCollection, FontDescriptor) {
    let original = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/support/CSSTest/csstest-basic-regular.ttf");
    std::fs::copy(original, path).expect("a copy of the test font");
    let file = FontFile::new_from_path(path).expect("a font file");
    let collection = FontCollection::from_loader(CustomFontCollectionLoaderImpl::new(&[file]));
    let descriptor = collection
        .font_family(0)
        .expect("a family")
        .font(0)
        .expect("a font")
        .to_descriptor();
    (collection, descriptor)
}

fn faces_listed(collection: &FontCollection, family_name: &str) -> usize {
    let mut listed = 0;
    for_each_variation_in(collection, family_name, |_| listed += 1);
    listed
}

#[test]
fn a_face_whose_file_cannot_be_opened_is_left_out() {
    let path = |name: &str| {
        std::env::temp_dir().join(format!("preck-{name}-font-{}.ttf", std::process::id()))
    };

    // With its file the font is listed, so that an empty list below is the file's doing.
    let kept = path("kept");
    let (collection, descriptor) = collection_of_a_copy(&kept);
    // More than the one face of the file: DirectWrite adds simulated bold and oblique faces.
    assert_ne!(faces_listed(&collection, &descriptor.family_name), 0);

    // Another path, so that DirectWrite has nothing of this file that it kept from before.
    let gone = path("gone");
    let (collection, descriptor) = collection_of_a_copy(&gone);
    std::fs::remove_file(&gone).expect("the copy can be deleted");
    assert!(
        collection
            .font_from_descriptor(&descriptor)
            .expect("no error")
            .is_some(),
        "the collection still lists the font"
    );

    assert_eq!(faces_listed(&collection, &descriptor.family_name), 0);
    assert!(LocalFontIdentifier::new_in(&collection, descriptor.clone()).is_none());
    let identifier = LocalFontIdentifier {
        font_descriptor: descriptor.into(),
        face_index: 0,
    };
    assert!(identifier.font_data_and_index_in(&collection).is_none());
}
