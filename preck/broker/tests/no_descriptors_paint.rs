// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first process has no descriptors left (issue #1372): a content process's message for
//! painting that carries one cannot be taken. The process did nothing wrong, so the message is
//! refused but does not count towards ending it. `display_list.rs` holds the other half: what
//! the sender caused is counted.
//!
//! In a file of its own, with one test: it changes the limit of the whole process.

#![cfg(target_os = "linux")]

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::unbounded;
use embedder_traits::EventLoopWaker;
use paint_api::PaintMessage;
use preck_broker::ProcessRecord;
use servo_base::Epoch;
use servo_base::generic_channel::{GenericSharedMemory, SendError};
use servo_base::id::{
    Index, PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId,
};
use servo_config::opts::{self, Opts};
use servo_url::ServoUrl;
use webrender_api::{FontKey, IdNamespace};

const LONG: Duration = Duration::from_secs(30);

#[derive(Clone)]
struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {}
}

/// Sets the soft limit on open descriptors, and returns the one before.
fn set_limit(soft: libc::rlim_t) -> libc::rlim_t {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a valid place for the answer, and a valid limit.
    #[allow(unsafe_code)]
    unsafe {
        assert_eq!(libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit), 0);
        let before = limit.rlim_cur;
        limit.rlim_cur = soft;
        assert_eq!(libc::setrlimit(libc::RLIMIT_NOFILE, &limit), 0);
        before
    }
}

#[test]
fn a_message_that_the_first_process_cannot_take_is_not_counted() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    PipelineNamespace::install(PipelineNamespaceId(900));
    let record = ProcessRecord::quiet("test content process".to_owned());
    let webview = WebViewId::new(PainterId::from(IdNamespace(1)));
    let page = PipelineId {
        namespace_id: PipelineNamespaceId(1),
        index: Index::new(1).expect("an index"),
    };
    let url = ServoUrl::parse("http://www.own.example/").expect("an address");
    record.hold_pipeline(page, webview, &url);
    let (painting, port) = unbounded::<Result<PaintMessage, SendError>>();
    let api = preck_broker::admit_paint(&record, painting, Box::new(NoWaker));
    let epoch_arrives = |epoch: u32| {
        api.update_epoch(webview, page, Epoch(epoch));
        match port.recv_timeout(LONG) {
            Ok(Ok(PaintMessage::UpdateEpoch { epoch: got, .. })) => assert_eq!(got.0, epoch),
            _ => panic!("epoch {epoch} did not arrive"),
        }
    };
    epoch_arrives(1);

    // An honest message that carries a region of shared memory, and so a descriptor.
    let font = Arc::new(GenericSharedMemory::from_bytes(b"a font"));
    // No new descriptor from here on. What is open stays usable.
    let before = set_limit(0);
    // As many as would end a process if they counted.
    for _ in 0..1000 {
        api.add_font(FontKey::new(IdNamespace(1), 1), font.clone(), 0);
    }
    let deadline = Instant::now() + LONG;
    while record.refused() < 1000 && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    set_limit(before);

    assert_eq!(record.refused(), 1000);
    let refusal = &record.refusals()[0];
    assert_eq!(
        (refusal.channel, refusal.message),
        ("paint", "(unreadable)")
    );
    assert!(
        refusal.reason.contains(ipc_channel::RECEIVERS_FAULT),
        "{}",
        refusal.reason
    );
    assert_eq!(record.why_to_end(LONG), None);
    // The gate goes on.
    epoch_arrives(2);
}
