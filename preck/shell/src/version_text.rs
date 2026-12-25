// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// What the program calls itself (issue #963). `build.rs` includes this file and writes the answer
// into the build; `version.rs` includes it too, so that its tests can try it.

/// The number of the package alone for the release build of that number, and otherwise the number
/// with the commit it was built from, so that nobody takes another build for the release.
///
/// `release_tag` is what `PRECK_RELEASE_TAG` held when the program was built: only the release
/// workflow sets it. `commit` is the short id of the commit, if git could say it.
fn version_text(number: &str, release_tag: Option<&str>, commit: Option<&str>) -> String {
    if release_tag.and_then(|tag| tag.strip_prefix('v')) == Some(number) {
        return number.to_owned();
    }
    match commit {
        Some(commit) => format!("{number} ({commit})"),
        None => format!("{number} (not a release)"),
    }
}
