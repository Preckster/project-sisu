// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `Intl` on Boa tells a page about the person (issue #516, decision record 0003 section 10).
//!
//! The locale and the time zone that `Intl` uses where a script names none are what a page can read about
//! the person without asking, so they are the host's to choose and not the engine's. Boa's own choice is the
//! system's locale (`sys-locale`), which would tell a page the system's language even where the browser has
//! been told to say another one (the preference `intl_locale_override`). Every context that this crate makes
//! therefore gets what the host set here, and **until the host sets something, `en-US` and `UTC`**: the
//! two that tell nothing.
//!
//! The script thread of the browser is to call [`set_intl_defaults`] once, before the first runtime, with the
//! locale that `navigator.language` gives (`net_traits::get_current_locale`) and the time zone that the
//! page's `Date` shows. That call is part of milestone 5, when the first page runs on Boa; the test in
//! `preck/js/tests/intl.rs` shows what each choice does.
//!
//! What the browser tells a page today, which `Intl` must not exceed:
//!
//! - **Locale:** `navigator.language` and `navigator.languages` are the one locale of
//!   `net_traits::get_current_locale` (the preference `intl_locale_override` if set, otherwise the system's,
//!   `en-US` if it has none), and `Accept-Language` is the same single value, "to reduce fingerprinting".
//! - **Time zone:** `Date` shows the local time of the system, so a page can read the offset. A time zone's
//!   name is more than the offset, so this crate gives `Intl` a name only if the host passes one.

use std::sync::Mutex;

use boa_engine::Context;

/// The locale that `Intl` has until the host sets another.
pub const DEFAULT_LOCALE: &str = "en-US";

/// The time zone that `Intl.DateTimeFormat` has until the host sets another.
pub const DEFAULT_TIME_ZONE: &str = "UTC";

static DEFAULTS: Mutex<Option<(String, String)>> = Mutex::new(None);

/// Sets the locale (a language tag such as `"sv-SE"`) and the time zone (an IANA name such as
/// `"Europe/Stockholm"`, or `"UTC"`) that `Intl` uses where a script names none, in every context that this
/// crate makes after the call. A context that exists keeps what it was made with.
///
/// # Errors
/// If the locale is not a valid language tag or the time zone is not in the time zone data; what was set
/// before stays.
pub fn set_intl_defaults(locale: &str, time_zone: &str) -> Result<(), String> {
    // A context is the one place that checks both, and it is made once.
    Context::builder()
        .default_locale(locale)
        .default_time_zone(time_zone)
        .build()
        .map_err(|error| error.to_string())?;
    *DEFAULTS.lock().expect("the lock is not poisoned") =
        Some((locale.to_owned(), time_zone.to_owned()));
    Ok(())
}

/// The locale and the time zone that a context made now gets.
#[must_use]
pub fn intl_defaults() -> (String, String) {
    DEFAULTS
        .lock()
        .expect("the lock is not poisoned")
        .clone()
        .unwrap_or_else(|| (DEFAULT_LOCALE.to_owned(), DEFAULT_TIME_ZONE.to_owned()))
}
