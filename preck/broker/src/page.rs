// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The address of the page at the top of a tab, as the first process knows it (check 45 of
//! `docs/design/process-broker.md`).
//!
//! The content blocker judges a request by this page, and the person's switch for a site goes by
//! it. A content process wrote it in each request. A frame of the page may be in another process
//! than the page, so the address is not one record's to keep: the constellation makes one for each
//! page at the top of a tab, gives it to that page and to every frame in it, and writes into it as
//! the page's address changes.

use std::sync::{Arc, Mutex, PoisonError};

use servo_url::ServoUrl;

/// The address of one page at the top of a tab. A copy is the same address: what is written into
/// one is read from all.
#[derive(Clone, Debug)]
pub struct PageAddress(Arc<Mutex<ServoUrl>>);

impl PageAddress {
    pub fn new(url: &ServoUrl) -> PageAddress {
        PageAddress(Arc::new(Mutex::new(url.clone())))
    }

    /// The page is at `url` from now on.
    pub fn set(&self, url: &ServoUrl) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = url.clone();
    }

    pub fn get(&self) -> ServoUrl {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
