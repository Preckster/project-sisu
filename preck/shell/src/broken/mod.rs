// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! When a site does not work: the line under the toolbar, the pages for a load that failed, the
//! two warnings and the report (`docs/design/ux/broken-site.md`, issue #77).
//!
//! The files of this folder are the rules of that document as plain data and functions, with no
//! window and no engine in them, so that the tables of the document (sections 4.2, 4.3, 5.2 to
//! 5.4, 6.2, 7.2, 7.3, 9.4, 9.5 and 12.3) are their unit tests and run on any system. Every word
//! is in `strings/broken.rs`. Nothing here makes a request: a report is a text, and the three
//! addresses of [`report::FORM`], [`report::LIST`] and [`report::PRIVATE_FORM`] are only handed to
//! whatever opens a page (rule NW1).
//!
//! * [`memory`] is what is kept for the length of a run of the browser, for each kind of window
//!   (section 17).
//! * [`line`] is the line under the toolbar (section 4).
//! * [`failure`] is the page for a load that failed, and what the engine's errors become
//!   (section 5).
//! * [`warning`] is the certificate warning and the page that asks before a page is opened
//!   without encryption (sections 6 and 7).
//! * [`report`] is the report: its text, its ticks, and how an address is shortened (section 9).
//! * [`keys`] is where Tab stops on each of these screens (section 12).

pub mod failure;
pub mod keys;
pub mod line;
pub mod memory;
pub mod report;
pub mod warning;
