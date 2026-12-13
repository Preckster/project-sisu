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
use servo_url::ImmutableOrigin;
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
    let resource_threads = admit_resource_threads(&record, resource_threads);
    let storage_threads = admit_storage_threads(&record, storage_threads);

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

/// The channel to the network of the process that `record` stands for: what the process sends
/// into it passes the rules of [`resource`], and then goes to `resource_threads`.
pub fn admit_resource_threads(
    record: &Arc<ProcessRecord>,
    resource_threads: &ResourceThreads,
) -> ResourceThreads {
    ResourceThreads::new(gate(
        record,
        resource::CHANNEL,
        resource_threads.core_thread.clone(),
        resource::rule,
    ))
}

/// The four channels to storage of the process that `record` stands for.
pub fn admit_storage_threads(
    record: &Arc<ProcessRecord>,
    storage_threads: &StorageThreads,
) -> StorageThreads {
    let client_storage = gate(
        record,
        storage::CLIENT_STORAGE,
        storage_threads.sender(),
        storage::client_storage_rule,
    );
    record.set_client_storage_gate(client_storage.clone());
    StorageThreads::new(
        client_storage,
        gate(
            record,
            storage::INDEXED_DB,
            storage_threads.sender(),
            storage::indexed_db_rule,
        ),
        gate(
            record,
            storage::WEB_STORAGE,
            storage_threads.sender(),
            storage::web_storage_rule,
        ),
        gate(
            record,
            storage::CACHE_STORAGE,
            storage_threads.sender(),
            storage::cache_storage_rule,
        ),
    )
}

/// What a worker's manager process is given. Shared workers and service workers run in a process
/// of their own, whose script can ask for what a page's can; the process holds the site of the
/// origin that it was started for and no other (`docs/design/process-broker.md`, section 5.9).
pub struct AdmittedWorker {
    /// What the first process knows of the process.
    pub record: Arc<ProcessRecord>,
    /// The process's own channel to the network.
    pub resource_threads: ResourceThreads,
}

/// Make the channel to the network of a worker manager's process for `origin`. This is all that a
/// service worker's manager is given; a shared worker's manager also has storage
/// ([`admit_storage_threads`] with the same record).
pub fn admit_worker(
    label: String,
    origin: &ImmutableOrigin,
    resource_threads: &ResourceThreads,
) -> AdmittedWorker {
    let record = ProcessRecord::for_origin(label, origin);
    let resource_threads = admit_resource_threads(&record, resource_threads);
    AdmittedWorker {
        record,
        resource_threads,
    }
}
