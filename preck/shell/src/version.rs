// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The version that About, `--version` and the report about a broken site show (issue #963).

// Written by `build.rs`. A file and not `env!`, so that a cache of compiled crates sees it change.
include!(concat!(env!("OUT_DIR"), "/version.rs"));

/// The version of the running browser: `1.2.3` in the release build, `1.2.3 (abc1234def)` in any
/// other.
pub fn version() -> &'static str {
    VERSION
}

#[cfg(test)]
mod tests {
    use super::*;

    include!("version_text.rs");

    #[test]
    fn a_release_build_is_the_number_alone() {
        assert_eq!(
            version_text("1.4.2", Some("v1.4.2"), Some("abc1234def")),
            "1.4.2"
        );
    }

    #[test]
    fn any_other_build_says_that_it_is_one() {
        assert_eq!(
            version_text("1.4.2", None, Some("abc1234def")),
            "1.4.2 (abc1234def)"
        );
        assert_eq!(version_text("1.4.2", None, None), "1.4.2 (not a release)");
        // The tag of another number does not make a release of this one.
        for tag in ["v1.4.1", "v1.4.2-rc.1", "1.4.2", ""] {
            assert_eq!(
                version_text("1.4.2", Some(tag), Some("abc1234def")),
                "1.4.2 (abc1234def)",
                "{tag:?}"
            );
        }
    }

    #[test]
    fn this_build_is_of_the_package_and_is_told_from_the_release() {
        let number = env!("CARGO_PKG_VERSION");
        if option_env!("PRECK_RELEASE_TAG").is_some() {
            assert!(version().starts_with(number));
        } else {
            let rest = version().strip_prefix(number).expect("starts with number");
            assert!(rest.starts_with(" (") && rest.ends_with(')'), "{rest:?}");
        }
    }
}
