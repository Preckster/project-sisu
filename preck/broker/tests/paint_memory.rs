// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! #744: the messages for painting wait in a queue with no end, so what they carry is counted in
//! their process's share of the first process's descriptors until painting has taken it, and no
//! more waits than the share. The test counts the descriptors of the whole program, so it has a
//! program of its own.

#![cfg(target_os = "linux")]

use paint_api::{ImageUpdate, PaintMessage, SerializableImageData};
use preck_broker::ProcessRecord;
use servo_base::generic_channel::{GenericSharedMemory, use_ipc};
use servo_base::id::{PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::units::DeviceIntSize;
use webrender_api::{IdNamespace, ImageDescriptor, ImageDescriptorFlags, ImageFormat, ImageKey};

fn descriptors() -> usize {
    std::fs::read_dir("/proc/self/fd")
        .expect("the descriptors of this program")
        .count()
}

#[test]
fn check_744_a_region_that_waits_for_painting_is_counted_until_it_is_taken() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    assert!(use_ipc(), "the channels are between processes");
    let painter = PainterId::from(IdNamespace(21));
    let record = ProcessRecord::quiet("painting");
    PipelineNamespace::install(PipelineNamespaceId(532));
    let url = ServoUrl::parse("http://own.example/").expect("an address");
    record.hold_pipeline(PipelineId::new(), WebViewId::new(painter), &url);
    record.hold_image_keys((0..32).map(|index| ImageKey::new(IdNamespace(21), index)));
    let descriptor = ImageDescriptor {
        format: ImageFormat::BGRA8,
        size: DeviceIntSize::new(1, 1),
        stride: None,
        offset: 0,
        flags: ImageDescriptorFlags::empty(),
    };
    let before = descriptors();
    let updates = (0..32)
        .map(|index| {
            ImageUpdate::AddImage(
                ImageKey::new(IdNamespace(21), index),
                descriptor,
                SerializableImageData::Raw(GenericSharedMemory::from_bytes(&[index as u8; 4])),
                false,
            )
        })
        .collect();
    assert_eq!(descriptors(), before + 32);
    let counted = record.answers().descriptors();
    let message = PaintMessage::UpdateImages(painter, updates);
    let passed = preck_broker::paint::rule(&record, message).expect("the rule passes it on");
    // No copy is made: the regions wait as they came.
    assert_eq!(descriptors(), before + 32);
    assert_eq!(record.answers().descriptors(), counted + 32);
    let PaintMessage::UpdateImages(_, updates) = passed else {
        panic!("another message");
    };
    assert_eq!(updates.len(), 32);
    for (index, update) in updates.into_iter().enumerate() {
        let ImageUpdate::AddImage(_, _, SerializableImageData::Raw(data), _) = update else {
            panic!("another update");
        };
        assert_eq!(&*data, &[index as u8; 4]);
        // What painting does with it: the bytes are its own, and the region is dropped.
        drop(data.into_arc_vec());
    }
    assert_eq!(descriptors(), before);
    assert_eq!(record.answers().descriptors(), counted);
}
