// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A media process that has been taken over sends a frame in a block of memory that it can still
//! shrink, which would end the content process as it copies the frame (`SIGBUS`). The channel
//! does not take such a block, and every player gets an error.
//!
//! The media process writes its packets itself here, since the library seals the blocks that it
//! makes. As in `preck/broker/tests/shared_blocks.rs`, an honest message and the socket of the
//! channel are taken from ordinary channels, through plain sockets of the test's own.

#![cfg(target_os = "linux")]

mod common;

use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;

use common::*;
use ipc_channel::ipc::{self, IpcSender, IpcSharedMemory};
use preck_media::{FromMedia, ToMedia};
use servo_media_player::{PlayerEvent, StreamType};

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

#[test]
fn a_frame_in_a_block_that_can_be_shrunk_is_refused() {
    let (to_media, _from_content) = ipc::channel::<ToMedia>().unwrap();
    let (to_content, from_media) = ipc::channel::<FromMedia>().unwrap();
    let backend = remote(to_media, from_media, patient());
    // The first player is number 1.
    let element = Element::new(&backend, 1, StreamType::Seekable);

    let directory = std::env::temp_dir().join(format!("preck-media-{}", std::process::id()));
    std::fs::create_dir(&directory).expect("a directory");
    let (_, socket) = capture(&directory.join("socket"), to_content);
    let (honest, sealed) = capture(
        &directory.join("message"),
        FromMedia::FrameReady {
            player: 1,
            slot: 0,
            width: 2,
            height: 2,
            block: IpcSharedMemory::from_bytes(&[5; 16]),
        },
    );

    // Sent by hand, the honest frame is drawn.
    send_packet(&socket, &honest, &sealed);
    element.wait_for("a frame", |event| {
        matches!(event, PlayerEvent::VideoFrameUpdated)
    });

    // The same message, with a block of the sender's own making, which has no seal.
    let block = unsafe {
        let fd = libc::memfd_create(c"hostile".as_ptr(), libc::MFD_CLOEXEC);
        assert!(fd >= 0);
        let fd = OwnedFd::from_raw_fd(fd);
        assert_eq!(libc::ftruncate(fd.as_raw_fd(), 16), 0);
        fd
    };
    send_packet(&socket, &honest, &block);
    element.wait_for_error();
    assert_eq!(*element.frames.lock().unwrap(), [(2, 2, 5)]);
    assert_eq!(backend.refusals().count(), 1);
    std::fs::remove_dir_all(&directory).expect("removed");
}
