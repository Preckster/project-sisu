// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The legal wording of the first-run screen, and nothing else (rule FN9 of
//! `docs/design/first-run.md`). Nobody on this project writes these texts but a lawyer and the
//! owner (issue #172). Until they are approved each is a marked place, and
//! `etc/ci/check_legal_texts.py` fails a release build while this file holds a mark.

/// The identifier of the terms (rule FN8). Number 0000 is that of the marked places: no text has
/// been published.
pub const TERMS_ID: &str = "terms-0000";
/// The identifier of the privacy notice.
pub const PRIVACY_ID: &str = "privacy-0000";

pub const PRIVACY_SHORT: &str = "[THE PRIVACY NOTICE, STILL TO BE WRITTEN]";
pub const TERMS_SHORT: &str = "[THE TERMS OF USE, STILL TO BE WRITTEN]";
pub const ACCEPT_MEANING: &str = "[WHAT ACCEPTING MEANS, STILL TO BE WRITTEN]";
pub const PRIVACY_FULL: &str = "[THE FULL PRIVACY NOTICE, STILL TO BE WRITTEN]";
pub const TERMS_FULL: &str = "[THE FULL TERMS OF USE, STILL TO BE WRITTEN]";
