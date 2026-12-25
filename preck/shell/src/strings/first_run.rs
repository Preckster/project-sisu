// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the first-run screen that are not legal wording (section 12 of
//! `docs/design/first-run.md`). The legal wording is in `legal.rs`.

pub const TITLE: &str = "Before you start";
pub const STEP_1: &str = "Step 1 of 2";
pub const STEP_2: &str = "Step 2 of 2";
pub const PRIVACY_HEADING: &str = "Privacy notice";
pub const TERMS_HEADING: &str = "Terms of use";
pub const SHOW_FULL: &str = "Show the full text";
/// The names of the two buttons above for a screen reader: each begins with the words drawn.
pub const SHOW_PRIVACY_NAME: &str = "Show the full text of the privacy notice";
pub const SHOW_TERMS_NAME: &str = "Show the full text of the terms of use";
pub const QUIT: &str = "Quit";
pub const QUIT_NOTE: &str = "If you quit, nothing is saved on this computer and nothing is sent.";
pub const ACCEPT: &str = "Accept and continue";
pub const BACK: &str = "Back";
pub const VERSION: &str = "Version: ";
pub const MODE_HEADING: &str = "Choose a protection mode";
pub const MODE_GROUP: &str = "Protection mode";
pub const UF_KEEPS: &str = "You stay signed in to sites when you close the browser.";
pub const UF_HTTP: &str = "A page without encryption opens, marked \u{201c}Not secure\u{201d}.";
pub const PF_DELETES: &str = "Cookies and site data are deleted every time you close the browser.";
pub const PF_HTTP: &str = "A page without encryption opens only after you agree.";
pub const PF_WARNING: &str = "Some sites will not work properly, and some logins will not be kept.";
pub const COMPARE: &str = "Compare the two";
pub const START: &str = "Start browsing";
pub const NO_CHOICE: &str = "Choose User-friendly or Privacy first to continue.";
/// Followed by the folder.
pub const NOT_WRITTEN: &str = "The profile could not be written: ";
pub const COMPARE_HEADING: &str = "What each mode sets";
pub const COMPARE_SETTING: &str = "Setting";
pub const CMP_CLOSE: &str = "Cookies and site data when you close the browser";
pub const CMP_CLOSE_UF: &str = "Kept";
pub const CMP_CLOSE_PF: &str = "Deleted";
pub const CMP_HTTP: &str = "Pages without encryption";
pub const CMP_HTTP_UF: &str = "Opened, marked \u{201c}Not secure\u{201d}";
pub const CMP_HTTP_PF: &str = "Tried with encryption first; opened without it only after you agree";
pub const CMP_MAKERS: &str = "Sent about you to the makers of this browser";
pub const CMP_MAKERS_BOTH: &str = "Nothing";
