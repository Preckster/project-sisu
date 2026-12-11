// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first channel between the launcher and a child: how the child comes to have a way to
//! speak to the process that started it.
//!
//! * **On Windows** the child inherits it (issue #91, `docs/decisions/0004-windows-transport.md`).
//!   The launcher makes two things before it starts the child: a control pipe, over which the
//!   child will ask the first process to pass handles for it, and the channel on which the child
//!   reports. The child's end of each is a handle that the child inherits, and the two numbers
//!   are what follows `--content-process` on its command line. The child looks up no name and
//!   opens nothing, so it can be started under a token that may open neither.
//! * **Elsewhere** it is a meeting point with a name, as before: the launcher makes a one-shot
//!   server, and the child connects to the name on its command line.
//!
//! [`Meeting`] is the launcher's side, and [`connect`] the child's.

use std::io;
use std::process::Command;

use ipc_channel::IpcError;
use ipc_channel::ipc::{IpcReceiver, IpcSender};

use crate::Payload;
use crate::lockdown::Inherited;
use crate::process::ChildProcess;
use crate::protocol::FromChild;

/// What the launcher gets when the child has spoken for the first time: the channel on which
/// the child goes on to report, and its first message.
pub(crate) type FirstMessage<P> = (IpcReceiver<FromChild<P>>, FromChild<P>);

#[cfg(not(windows))]
mod system {
    use ipc_channel::ipc::IpcOneShotServer;

    use super::*;

    /// The launcher's side: a meeting point with a name.
    pub(crate) struct Meeting<P: Payload> {
        server: IpcOneShotServer<FromChild<P>>,
        token: String,
    }

    impl<P: Payload> Meeting<P> {
        pub(crate) fn new() -> io::Result<Meeting<P>> {
            let (server, token) = IpcOneShotServer::new()?;
            Ok(Meeting { server, token })
        }

        /// What the child is told on its command line.
        pub(crate) fn token(&self) -> &str {
            &self.token
        }

        /// Start the child with `start`. It inherits nothing that has to be named.
        pub(crate) fn spawn(
            &mut self,
            command: &mut Command,
            start: impl FnOnce(&mut Command, &Inherited) -> io::Result<ChildProcess>,
        ) -> io::Result<ChildProcess> {
            start(command, &Inherited::default())
        }

        /// To be called as soon as the child exists.
        pub(crate) fn child_exists(&mut self, _child: &ChildProcess) -> io::Result<()> {
            Ok(())
        }

        /// Wait for the child's first message. This cannot be given a time limit; the caller
        /// runs it on a thread of its own.
        pub(crate) fn accept(self) -> Result<FirstMessage<P>, IpcError> {
            self.server.accept()
        }
    }

    /// The child's side: connect to the meeting point that `token` names.
    pub(crate) fn connect<P: Payload>(token: &str) -> io::Result<IpcSender<FromChild<P>>> {
        IpcSender::connect(token.to_owned())
    }
}

#[cfg(windows)]
mod system {
    use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
    use std::sync::Mutex;

    use ipc_channel::ipc;
    use ipc_channel::platform::broker::{
        ChildLink, enter_child, large_send_limit, set_large_send_limit,
    };
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    use windows_sys::Win32::Storage::FileSystem::{FILE_TYPE_PIPE, GetFileType};

    use super::*;
    use crate::launcher::LARGE_SEND_LIMIT;

    /// What a token begins with, so that a child that is given something else says so.
    const PREFIX: &str = "inherited:";

    /// One start at a time. A handle is inheritable only while its own child is being started,
    /// and a child inherits every handle of this process that is inheritable at that moment; so
    /// two starts at once would give each child the other's first channel as well.
    static STARTING: Mutex<()> = Mutex::new(());

    /// The launcher's side: the two ends that the child is to inherit, until it has them.
    pub(crate) struct Meeting<P: Payload> {
        link: Option<ChildLink>,
        /// The child's sending end of the first channel. This process closes its own handle to
        /// it once the child has been started, so that the channel closes when the child ends.
        for_child: Option<OwnedHandle>,
        receiver: IpcReceiver<FromChild<P>>,
        token: String,
    }

    impl<P: Payload> Meeting<P> {
        pub(crate) fn new() -> io::Result<Meeting<P>> {
            // A process that starts a child is a first process: from here on a child that takes
            // nothing must not hold one of its threads in `send` for ever (issue #243). A limit
            // that the program has set itself is left as it is.
            if large_send_limit().is_none() {
                set_large_send_limit(Some(LARGE_SEND_LIMIT));
            }
            let link = ChildLink::new()?;
            let (sender, receiver) = ipc::channel::<FromChild<P>>()?;
            let for_child = OwnedHandle::from(sender);
            let token = format!(
                "{PREFIX}{:x},{:x}",
                link.child_end() as usize,
                for_child.as_raw_handle() as usize
            );
            Ok(Meeting {
                link: Some(link),
                for_child: Some(for_child),
                receiver,
                token,
            })
        }

        /// What the child is told on its command line: the numbers of its two handles.
        pub(crate) fn token(&self) -> &str {
            &self.token
        }

        /// Start the child with `start`, with the two handles inherited. `start` is told which
        /// they are, for a lockdown that makes the child itself and gives it a list.
        pub(crate) fn spawn(
            &mut self,
            command: &mut Command,
            start: impl FnOnce(&mut Command, &Inherited) -> io::Result<ChildProcess>,
        ) -> io::Result<ChildProcess> {
            let for_child = self.for_child.take();
            let handles: Vec<RawHandle> = self
                .link
                .iter()
                .map(ChildLink::child_end)
                .chain(for_child.iter().map(AsRawHandle::as_raw_handle))
                .collect();

            let one_at_a_time = STARTING.lock().unwrap_or_else(|error| error.into_inner());
            let result = handles
                .iter()
                .try_for_each(|&handle| set_inheritable(handle, true))
                .and_then(|()| start(command, &Inherited::new(handles.clone())));
            for &handle in &handles {
                // The handles are this process's own, and valid, so this can only fail if the
                // first call did, and then there is nothing to take back.
                let _ = set_inheritable(handle, false);
            }
            drop(one_at_a_time);

            if result.is_err() {
                // No child has the other end of the control pipe.
                self.link = None;
            }
            // `for_child` is closed when this returns: the child has a handle of its own to the
            // sending end, or there is no child.
            result
        }

        /// To be called as soon as the child exists: the first process begins to pass handles
        /// for it.
        pub(crate) fn child_exists(&mut self, child: &ChildProcess) -> io::Result<()> {
            match self.link.take() {
                Some(link) => link.serve(child.as_handle()),
                None => Ok(()),
            }
        }

        /// Wait for the child's first message. It ends with an error when the child has ended,
        /// because the child holds the only sending end.
        pub(crate) fn accept(self) -> Result<FirstMessage<P>, IpcError> {
            let message = self.receiver.recv()?;
            Ok((self.receiver, message))
        }
    }

    fn set_inheritable(handle: RawHandle, inheritable: bool) -> io::Result<()> {
        let flags = if inheritable { HANDLE_FLAG_INHERIT } else { 0 };
        // SAFETY: a plain call on a handle that this process owns.
        #[allow(unsafe_code)]
        let done = unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, flags) };
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    /// The child's side: take the two handles that this process inherited. The control pipe is
    /// entered first, because the first message already carries a handle.
    pub(crate) fn connect<P: Payload>(token: &str) -> io::Result<IpcSender<FromChild<P>>> {
        let (control, first) = parse(token).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "what follows --content-process is not `{PREFIX}` and the numbers of two \
                     handles: {token:?}"
                ),
            )
        })?;
        enter_child(own(control)?)?;
        Ok(IpcSender::from(own(first)?))
    }

    fn parse(token: &str) -> Option<(usize, usize)> {
        let (control, first) = token.strip_prefix(PREFIX)?.split_once(',')?;
        let control = usize::from_str_radix(control, 16).ok()?;
        let first = usize::from_str_radix(first, 16).ok()?;
        (control != first).then_some((control, first))
    }

    /// Take a handle that this process inherited as its own, if it is a pipe.
    fn own(number: usize) -> io::Result<OwnedHandle> {
        let handle = number as RawHandle;
        // SAFETY: `GetFileType` only reads; a number that is no handle gives "unknown".
        #[allow(unsafe_code)]
        let file_type = unsafe { GetFileType(handle) };
        if file_type != FILE_TYPE_PIPE {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "handle {number:#x}, named after --content-process, is not a pipe that this \
                     process inherited"
                ),
            ));
        }
        // SAFETY: the launcher made this handle for this process, let it inherit it, and named
        // it on the command line; nothing else in this process knows of it. It was just seen to
        // be an open pipe.
        #[allow(unsafe_code)]
        let owned = unsafe { OwnedHandle::from_raw_handle(handle) };
        Ok(owned)
    }

    #[cfg(test)]
    mod tests {
        use super::parse;

        #[test]
        fn a_token_is_two_different_numbers() {
            assert_eq!(parse("inherited:1a4,2f0"), Some((0x1a4, 0x2f0)));
            assert_eq!(parse("inherited:1a4,1a4"), None);
            assert_eq!(parse("inherited:1a4"), None);
            assert_eq!(parse("inherited:,2f0"), None);
            assert_eq!(parse("inherited:xyz,2f0"), None);
            // The name of a meeting point, as the other systems and older builds pass it.
            assert_eq!(parse("7c0f7b9e-1c3a-4a0f-9f5e-0a1b2c3d4e5f"), None);
        }
    }
}

pub(crate) use system::{Meeting, connect};
