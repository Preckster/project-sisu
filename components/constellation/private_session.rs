// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The threads of a private session, and how those of the next one are made. A private session
//! ends when the last private web view is closed (`docs/design/ux/windows.md`, PV4).

use std::sync::{Arc, Mutex};

use net_traits::ResourceThreads;
use storage_traits::StorageThreads;

/// The network and storage threads of the current private session. The constellation replaces
/// them when a session ends; the embedder's managers read them here.
#[derive(Clone)]
pub struct PrivateSessionThreads(Arc<Mutex<(ResourceThreads, StorageThreads)>>);

impl PrivateSessionThreads {
    pub fn new(resource_threads: ResourceThreads, storage_threads: StorageThreads) -> Self {
        Self(Arc::new(Mutex::new((resource_threads, storage_threads))))
    }

    pub fn resource_threads(&self) -> ResourceThreads {
        self.0.lock().expect("Lock poisoned").0.clone()
    }

    pub fn storage_threads(&self) -> StorageThreads {
        self.0.lock().expect("Lock poisoned").1.clone()
    }

    pub(crate) fn replace(
        &self,
        resource_threads: ResourceThreads,
        storage_threads: StorageThreads,
    ) {
        *self.0.lock().expect("Lock poisoned") = (resource_threads, storage_threads);
    }
}

/// Starts the threads of a new private session, with nothing stored. The number is that of the
/// session.
pub type NewPrivateSessionThreads = Box<dyn FnMut(u64) -> (ResourceThreads, StorageThreads) + Send>;
