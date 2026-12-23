// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The words of the menu (section 3 of `docs/design/ux/menu.md`, and the two buttons and the
//! line of `docs/design/updater.md`, section 13).

pub const MENU: &str = "Menu";
/// The button's description while the dot is shown.
pub const DOT: &str = "An update is waiting.";
pub const ZOOM: &str = "Zoom";
pub const NEW_WINDOW: &str = "New window";
pub const NEW_PRIVATE_WINDOW: &str = "New private window";
pub const PRINT: &str = "Print";
pub const ABOUT: &str = "About";
pub const RESTART_NOW: &str = "Restart now";
pub const DOWNLOAD_NOW: &str = "Download now";

/// The line for a package that waits (the string `about_waiting`).
pub fn about_waiting(version: &str) -> String {
    format!(
        "Version {version} has been downloaded. It is installed when you next start the browser."
    )
}
