// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! F44 (issue #687): a content process sends painting an image whose block of memory it then
//! shrinks. Painting copies the block, and a copy of a shrunk block ends the process that makes
//! it (`SIGBUS`). The first process refuses the message and lives.
//!
//! The content process writes its packets itself, as a process that has been taken over would:
//! the library seals the blocks that it makes, so this one is not one of them. The test takes an
//! honest message and the socket of painting's channel from ordinary channels, through plain
//! sockets of its own that show what travels.

#![cfg(target_os = "linux")]

use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::time::Duration;

use embedder_traits::EventLoopWaker;
use ipc_channel::ipc::IpcSender;
use paint_api::{CrossProcessPaintApi, ImageUpdate, PaintMessage, SerializableImageData};
use preck_broker::{ProcessRecord, admit_paint};
use servo_base::generic_channel::{GenericSharedMemory, use_ipc};
use servo_base::id::{PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::{IdNamespace, ImageDescriptor, ImageDescriptorFlags, ImageFormat, ImageKey};

const SIDE: i32 = 512;
const LENGTH: usize = (SIDE * SIDE * 4) as usize;

struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(NoWaker)
    }

    fn wake(&self) {}
}

/// A plain socket that listens at `path`, of the kind that the channels are made of.
fn listen(path: &Path) -> OwnedFd {
    unsafe {
        let fd = libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0);
        assert!(fd >= 0);
        let mut address: libc::sockaddr_un = mem::zeroed();
        address.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (place, byte) in address
            .sun_path
            .iter_mut()
            .zip(path.as_os_str().as_encoded_bytes())
        {
            *place = *byte as libc::c_char;
        }
        let length = mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
        assert_eq!(libc::bind(fd, (&raw const address).cast(), length), 0);
        assert_eq!(libc::listen(fd, 1), 0);
        OwnedFd::from_raw_fd(fd)
    }
}

/// What `send` puts on the wire: the bytes of the packet, and its one descriptor.
fn capture<T: serde::Serialize>(path: &Path, message: T) -> (Vec<u8>, OwnedFd) {
    let listener = listen(path);
    let sender = IpcSender::<T>::connect(path.to_str().expect("a path").to_owned())
        .expect("a channel to the socket");
    unsafe {
        let socket = libc::accept(
            listener.as_raw_fd(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        assert!(socket >= 0);
        let socket = OwnedFd::from_raw_fd(socket);
        sender.send(message).expect("sent");

        let mut bytes = vec![0u8; 64 * 1024];
        let mut iovec = libc::iovec {
            iov_base: bytes.as_mut_ptr().cast(),
            iov_len: bytes.len(),
        };
        let mut control = [0u64; 8];
        let mut header: libc::msghdr = mem::zeroed();
        header.msg_iov = &raw mut iovec;
        header.msg_iovlen = 1;
        header.msg_control = control.as_mut_ptr().cast();
        header.msg_controllen = mem::size_of_val(&control) as _;
        let read = libc::recvmsg(socket.as_raw_fd(), &raw mut header, libc::MSG_CMSG_CLOEXEC);
        assert!(read > 0);
        bytes.truncate(read as usize);
        let first = libc::CMSG_FIRSTHDR(&header);
        assert!(!first.is_null(), "a descriptor travels with the message");
        assert_eq!(
            (*first).cmsg_len as usize,
            libc::CMSG_LEN(mem::size_of::<RawFd>() as u32) as usize,
            "one descriptor"
        );
        let fd = libc::CMSG_DATA(first).cast::<RawFd>().read_unaligned();
        (bytes, OwnedFd::from_raw_fd(fd))
    }
}

/// One packet as it is, with one descriptor.
fn send_packet(socket: &OwnedFd, bytes: &[u8], fd: &OwnedFd) {
    unsafe {
        let mut iovec = libc::iovec {
            iov_base: bytes.as_ptr() as *mut libc::c_void,
            iov_len: bytes.len(),
        };
        let mut control = [0u64; 8];
        let length = mem::size_of::<RawFd>() as u32;
        let mut header: libc::msghdr = mem::zeroed();
        header.msg_iov = &raw mut iovec;
        header.msg_iovlen = 1;
        header.msg_control = control.as_mut_ptr().cast();
        header.msg_controllen = libc::CMSG_SPACE(length) as _;
        let first = libc::CMSG_FIRSTHDR(&header);
        (*first).cmsg_level = libc::SOL_SOCKET;
        (*first).cmsg_type = libc::SCM_RIGHTS;
        (*first).cmsg_len = libc::CMSG_LEN(length) as _;
        libc::CMSG_DATA(first)
            .cast::<RawFd>()
            .write_unaligned(fd.as_raw_fd());
        let sent = libc::sendmsg(socket.as_raw_fd(), &header, libc::MSG_EOR);
        assert_eq!(sent, bytes.len() as isize);
    }
}

fn image(painter: PainterId, key: u32, pixels: u8) -> PaintMessage {
    let descriptor = ImageDescriptor::new(
        SIDE,
        SIDE,
        ImageFormat::BGRA8,
        ImageDescriptorFlags::empty(),
    );
    let data = GenericSharedMemory::from_byte(pixels, LENGTH);
    let update = ImageUpdate::AddImage(
        ImageKey::new(IdNamespace(3), key),
        descriptor,
        SerializableImageData::Raw(data),
        false,
    );
    PaintMessage::UpdateImages(painter, std::iter::once(update).collect())
}

#[test]
fn check_f44_an_image_whose_block_is_shrunk_is_refused_and_the_first_process_lives() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    assert!(use_ipc(), "the channels are between processes");
    PipelineNamespace::install(PipelineNamespaceId(9));

    let record = ProcessRecord::quiet("test");
    let webview = WebViewId::new(PainterId::from(IdNamespace(3)));
    let url = ServoUrl::parse("https://own.example/").expect("an address");
    record.hold_url(&url);
    record.hold_pipeline(PipelineId::new(), webview, &url);
    let painter = PainterId::from(webview);
    record.hold_image_keys([ImageKey::new(IdNamespace(3), 1)]);

    let (painting, painting_port) = crossbeam_channel::unbounded();
    let api: CrossProcessPaintApi = admit_paint(&record, painting, Box::new(NoWaker));

    let directory = std::env::temp_dir().join(format!("preck-f44-{}", std::process::id()));
    std::fs::create_dir(&directory).expect("a directory");
    let (_, socket) = capture(&directory.join("socket"), api);
    let (honest, sealed) = capture(&directory.join("message"), image(painter, 1, 0x11));

    // The same message, with a block of the process's own making, which it then shrinks.
    let block = unsafe {
        let fd = libc::memfd_create(c"hostile".as_ptr(), libc::MFD_CLOEXEC);
        assert!(fd >= 0);
        let fd = OwnedFd::from_raw_fd(fd);
        assert_eq!(libc::ftruncate(fd.as_raw_fd(), LENGTH as libc::off_t), 0);
        fd
    };
    send_packet(&socket, &honest, &block);
    assert_eq!(unsafe { libc::ftruncate(block.as_raw_fd(), 4096) }, 0);
    // An honest one after it, on the same channel, is the first that reaches painting.
    send_packet(&socket, &honest, &sealed);

    let message = painting_port
        .recv_timeout(Duration::from_secs(10))
        .expect("painting gets the honest image")
        .expect("a message");
    let PaintMessage::UpdateImages(_, mut updates) = message else {
        panic!("not an image");
    };
    let Some(ImageUpdate::AddImage(_, _, data, _)) = updates.pop() else {
        panic!("not an image");
    };
    // The copy that painting makes.
    let pixels = match webrender_api::ImageData::from(data) {
        webrender_api::ImageData::Raw(pixels) => pixels,
        _ => panic!("not raw pixels"),
    };
    assert_eq!(pixels.len(), LENGTH, "the block that was sent whole");
    assert!(pixels.iter().all(|byte| *byte == 0x11));
    assert!(
        painting_port
            .recv_timeout(Duration::from_millis(500))
            .is_err(),
        "the image with the shrunk block did not reach painting"
    );
    drop(record);
    std::fs::remove_dir_all(&directory).expect("removed");
}
