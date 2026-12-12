// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Admitting a content process: the channels that the first process gives it, in place of the
//! ones that every process shared.

use std::sync::Arc;

use crossbeam_channel::Sender;
use embedder_traits::{EmbedderMsg, EventLoopWaker, ScriptToEmbedderChan};
use net_traits::ResourceThreads;
use servo_base::generic_channel::GenericSend;
use storage_traits::StorageThreads;

use crate::gate::gate;
use crate::record::ProcessRecord;
use crate::{embedder, resource, storage};

/// What a content process is given, and what the first process keeps to know it by.
pub struct Admitted {
    /// What the first process knows of the process. The constellation fills it in.
    pub record: Arc<ProcessRecord>,
    /// The process's own channel to the network.
    pub resource_threads: ResourceThreads,
    /// The process's own channels to storage.
    pub storage_threads: StorageThreads,
    /// The process's own way to the embedder.
    pub script_to_embedder_sender: ScriptToEmbedderChan,
}

/// Make the channels of one content process. `resource_threads` and `storage_threads` are the
/// ones that every process shared and that the first process keeps; each channel of the content
/// process ends in a gate that passes what the rules allow on to them.
///
/// The gates are threads of the first process, which end with the process.
pub fn admit(
    label: String,
    resource_threads: &ResourceThreads,
    storage_threads: &StorageThreads,
    embedder_chan: Sender<EmbedderMsg>,
    waker: Box<dyn EventLoopWaker>,
) -> Admitted {
    let record = ProcessRecord::new(label);
    admit_with(
        record,
        resource_threads,
        storage_threads,
        embedder_chan,
        waker,
    )
}

/// As [`admit`], for a record that the caller has made.
pub fn admit_with(
    record: Arc<ProcessRecord>,
    resource_threads: &ResourceThreads,
    storage_threads: &StorageThreads,
    embedder_chan: Sender<EmbedderMsg>,
    waker: Box<dyn EventLoopWaker>,
) -> Admitted {
    let resource_threads = ResourceThreads::new(gate(
        &record,
        resource::CHANNEL,
        resource_threads.core_thread.clone(),
        resource::rule,
    ));

    let client_storage = gate(
        &record,
        storage::CLIENT_STORAGE,
        storage_threads.sender(),
        storage::client_storage_rule,
    );
    record.set_client_storage_gate(client_storage.clone());
    let storage_threads = StorageThreads::new(
        client_storage,
        gate(
            &record,
            storage::INDEXED_DB,
            storage_threads.sender(),
            storage::indexed_db_rule,
        ),
        gate(
            &record,
            storage::WEB_STORAGE,
            storage_threads.sender(),
            storage::web_storage_rule,
        ),
        gate(
            &record,
            storage::CACHE_STORAGE,
            storage_threads.sender(),
            storage::cache_storage_rule,
        ),
    );

    let checked = Arc::clone(&record);
    let script_to_embedder_sender =
        ScriptToEmbedderChan::new_checked(embedder_chan, waker, move |message| {
            embedder::rule(&checked, message)
        });

    Admitted {
        record,
        resource_threads,
        storage_threads,
        script_to_embedder_sender,
    }
}
