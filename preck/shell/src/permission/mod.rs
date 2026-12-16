// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Permission questions (issue #322, `docs/design/ux/permission-prompts.md`): what a site may
//! ask for, what the person can answer, and what each answer remembers.
//!
//! * [`kind`] is what can be asked for, and what the engine's own list of kinds comes to.
//! * [`date`] is a day, which is all the profile keeps of when an allowance was last used.
//! * [`world`] is the rules: the tabs, the answers and the clocks, and what happens to a
//!   request. The tables of the specification, which a throwaway model worked, are its tests.
//! * [`question`] is the question itself: its lines, and the half second that its answers wait.
//!
//! Nothing here knows about Iced, the engine or a file, so the tables are checked by
//! `cargo test -p preck-shell --no-default-features`. What the window does with it is in
//! `app.rs`, `engine.rs`, `site_view.rs`, `panel.rs` and `access.rs`.

pub mod date;
pub mod kind;
pub mod question;
pub mod window;
pub mod world;

#[cfg(test)]
mod tests;

pub use date::Date;
pub use kind::{Feature, Form, Kind, Route};
pub use question::{Open, Pressed, Question};
pub use window::Permissions;
pub use world::{
    Answer, Closed, Outcome, Page, Remembered, RowFacts, RowState, Saved, Stored, TabId, TakenBack,
    World,
};

/// The kinds that this build asks about (rule PQ3). The camera and the microphone wait for
/// capture, which the engine does not ask the window about; and the question for the location
/// must not ship before it is known and stated where
/// the position comes from on each system, and whether finding it sends anything from the
/// computer (the owner's note 5 of section 17): the engine has a source on Linux only
/// (`geoclue.rs`), which may. So notifications and the clipboard have a question here (the
/// clipboard since issue #334: the window decides when a page reads it, `ClipboardGate` in
/// `engine.rs`), and a request for the location is refused without one. The rules of the others
/// are in `world.rs` and tested there; turning the location on is a change to this list and to
/// nothing else.
pub const OFFERED: [Kind; 2] = [Kind::Notifications, Kind::Clipboard];
