// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first channels between the launcher and a child: how the child comes to have a way to
//! speak to the process that started it, and a way to be told things by it.
//!
//! * **On Windows** the child inherits them (issue #91, `docs/decisions/0004-windows-transport.md`,
//!   and issue #271). The launcher makes three things before it starts the child: a control
//!   pipe, over which the child will ask the first process to pass handles for it; the channel
//!   on which the child reports; and the channel on which the child is told things. The
//!   child's end of each is a handle that the child inherits, and the three numbers are what
//!   follows `--content-process` on its command line. The child looks up no name, opens
//!   nothing and makes no channel, so it can be started under a token that may do none of
//!   these. The control pipe is also how the child gets every channel that it makes later
//!   (issue #272): it asks, and the first process makes the channel and puts both ends into
//!   the child.
//! * **Elsewhere** it is a meeting point with a name, as before: the launcher makes a one-shot
//!   server, the child connects to the name on its command line, makes the channel on which it
//!   is to be told things, and sends that channel's sending end in its first message.
//!
//! [`Meeting`] is the launcher's side, and [`connect`] the child's.

use std::io;
use std::process::Command;

use ipc_channel::IpcError;
use ipc_channel::ipc::{IpcReceiver, IpcSender};

use crate::Payload;
use crate::lockdown::Inherited;
use crate::process::ChildProcess;
use crate::protocol::{FromChild, ToChild};

/// What the launcher has when the child has spoken for the first time.
pub(crate) struct Accepted<P> {
    /// The channel on which the child goes on to report.
    pub(crate) from_child: IpcReceiver<FromChild<P>>,
    /// The child's first message.
    pub(crate) first_message: FromChild<P>,
    /// Where to tell the child things, on a system where the launcher made that channel
    /// (Windows). Elsewhere the child made it, and its sending end is in the first message.
    pub(crate) to_child: Option<IpcSender<ToChild<P>>>,
}

/// What a child has when it has reached the launcher.
pub(crate) struct Ends<P> {
    /// Where the child reports.
    pub(crate) to_launcher: IpcSender<FromChild<P>>,
    /// Where the child is told things.
    pub(crate) from_launcher: IpcReceiver<ToChild<P>>,
    /// The sending end of `from_launcher`, on a system where the child made that channel and
    /// has to send this to the launcher in its first message. On Windows the launcher made the
    /// channel and has kept this end, and there is nothing to send.
    pub(crate) for_launcher: Option<IpcSender<ToChild<P>>>,
}

#[cfg(not(windows))]
mod system {
    use ipc_channel::ipc::{self, IpcOneShotServer};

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
        pub(crate) fn accept(self) -> Result<Accepted<P>, IpcError> {
            let (from_child, first_message) = self.server.accept()?;
            Ok(Accepted {
                from_child,
                first_message,
                to_child: None,
            })
        }
    }

    /// The child's side: connect to the meeting point that `token` names, and make the channel
    /// on which this process is to be told things.
    pub(crate) fn connect<P: Payload>(token: &str) -> io::Result<Ends<P>> {
        let to_launcher = IpcSender::connect(token.to_owned())?;
        let (for_launcher, from_launcher) = ipc::channel::<ToChild<P>>()?;
        Ok(Ends {
            to_launcher,
            from_launcher,
            for_launcher: Some(for_launcher),
        })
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
    /// and a process that is made with no list inherits every handle of this process that is
    /// inheritable at that moment. Each child of the launcher is made with a list (issue #1066)
    /// and a program that the window starts with no inheritance (`start_program`); the lock is
    /// for a [`Lockdown::start`](crate::Lockdown::start) that does neither.
    static STARTING: Mutex<()> = Mutex::new(());

    /// The launcher's side: the three ends that the child is to inherit, until it has them, and
    /// the launcher's own ends of the two channels.
    pub(crate) struct Meeting<P: Payload> {
        link: Option<ChildLink>,
        /// The child's ends of the two channels: the sending end of the one on which it
        /// reports, and the receiving end of the one on which it is told things. This process
        /// closes its own handles to them once the child has been started, so that each channel
        /// closes when the child ends.
        for_child: Vec<OwnedHandle>,
        from_child: IpcReceiver<FromChild<P>>,
        /// The sending end of the channel on which the child is told things. The launcher makes
        /// that channel (issue #271), so that the child has to make none before it is locked
        /// down, nor to be: under the tokens of the Windows lockdown it could not.
        to_child: IpcSender<ToChild<P>>,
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
            let (reports, from_child) = ipc::channel::<FromChild<P>>()?;
            let (to_child, hears) = ipc::channel::<ToChild<P>>()?;
            // What is sent there counts for this child, and is closed with the rest when the
            // child has ended (issue #772). The child inherits the receiving end, so only this
            // process can say whose it is.
            if !to_child.is_read_by(&link) {
                return Err(io::Error::other(
                    "the channel on which the child is told things cannot be put on its account",
                ));
            }
            let reports = OwnedHandle::from(reports);
            // The receiving end is new and has read nothing, so it can be a handle.
            let hears = OwnedHandle::try_from(hears)?;
            let token = format!(
                "{PREFIX}{:x},{:x},{:x}",
                link.child_end() as usize,
                reports.as_raw_handle() as usize,
                hears.as_raw_handle() as usize
            );
            Ok(Meeting {
                link: Some(link),
                for_child: vec![reports, hears],
                from_child,
                to_child,
                token,
            })
        }

        /// What the child is told on its command line: the numbers of its three handles.
        pub(crate) fn token(&self) -> &str {
            &self.token
        }

        /// Start the child with `start`, with the three handles inherited. `start` is told
        /// which they are, for a lockdown that makes the child itself and gives it a list.
        pub(crate) fn spawn(
            &mut self,
            command: &mut Command,
            start: impl FnOnce(&mut Command, &Inherited) -> io::Result<ChildProcess>,
        ) -> io::Result<ChildProcess> {
            let for_child = std::mem::take(&mut self.for_child);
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
            // `for_child` is closed when this returns: the child has handles of its own to its
            // two ends, or there is no child.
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
        pub(crate) fn accept(self) -> Result<Accepted<P>, IpcError> {
            let first_message = self.from_child.recv()?;
            Ok(Accepted {
                from_child: self.from_child,
                first_message,
                to_child: Some(self.to_child),
            })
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

    /// The child's side: take the three handles that this process inherited. The control pipe
    /// is entered first, because a later message carries handles. Nothing is made here and
    /// nothing is opened: each of the three was made by the launcher.
    pub(crate) fn connect<P: Payload>(token: &str) -> io::Result<Ends<P>> {
        let (control, reports, hears) = parse(token).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "what follows --content-process is not `{PREFIX}` and the numbers of three \
                     handles: {token:?}"
                ),
            )
        })?;
        enter_child(own(control)?)?;
        Ok(Ends {
            to_launcher: IpcSender::from(own(reports)?),
            from_launcher: IpcReceiver::from(own(hears)?),
            for_launcher: None,
        })
    }

    /// The numbers of the control pipe, of the sending end on which the child reports and of
    /// the receiving end on which it is told things, if `token` is three different numbers.
    fn parse(token: &str) -> Option<(usize, usize, usize)> {
        let mut numbers = token
            .strip_prefix(PREFIX)?
            .split(',')
            .map(|number| usize::from_str_radix(number, 16).ok());
        let control = numbers.next()??;
        let reports = numbers.next()??;
        let hears = numbers.next()??;
        let different = control != reports && control != hears && reports != hears;
        (numbers.next().is_none() && different).then_some((control, reports, hears))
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
        use std::path::PathBuf;
        use std::time::{Duration, Instant};

        use ipc_channel::ipc::IpcSharedMemory;
        use ipc_channel::platform::broker::MOST_SHARED_IN_TRANSIT_TO_A_CHILD;
        use ipc_channel::{IpcError, TryRecvError};

        use super::*;
        use crate::kind::{ChildKind, Confinement};

        /// The launcher makes both channels of a child, and the child inherits one end of each
        /// (issue #271). Once the child has been started, the launcher must hold no handle to
        /// an end that is the child's: then each channel closes when the child ends, and the
        /// launcher's own end says so. A launcher that kept the child's receiving end would
        /// write to nobody for ever; one that kept the child's sending end would wait for a
        /// child that is gone.
        ///
        /// A program of Windows that ends at once stands for the child: it inherits the three
        /// handles, as a child does, and closes them by ending.
        #[test]
        fn once_the_child_is_started_the_launcher_holds_neither_of_its_ends() {
            const NOTICED_WITHIN: Duration = Duration::from_secs(5);

            let mut meeting = Meeting::<String>::new().expect("the three ends can be made");
            let system = std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into());
            let mut command = Command::new(PathBuf::from(system).join("System32\\cmd.exe"));
            command.args(["/c", "exit"]);
            let mut child = meeting
                .spawn(&mut command, |command, _| {
                    ChildProcess::spawn(ChildKind::Content, command)
                })
                .expect("a program of Windows starts");
            assert!(meeting.for_child.is_empty());
            child.wait();
            let ended = Instant::now();

            // To the child: a small message, which a pipe takes without a reader.
            let error = loop {
                let begin = ToChild::<String>::Begin {
                    kind: ChildKind::Content,
                    confinement: Confinement::Open,
                };
                match meeting.to_child.send(begin) {
                    Err(error) => break error,
                    Ok(()) => {
                        assert!(
                            ended.elapsed() < NOTICED_WITHIN,
                            "{NOTICED_WITHIN:?} after the child ended, the launcher can still \
                             write to the channel on which the child was told things: it holds \
                             the child's receiving end itself"
                        );
                        std::thread::sleep(Duration::from_millis(10));
                    },
                }
            };
            println!(
                "a small message to a child that has ended: an error {} ms after its end, \
                 with: {error:?}",
                ended.elapsed().as_millis()
            );

            // From the child: nothing was sent, and the channel has closed.
            let heard = meeting.from_child.try_recv_timeout(NOTICED_WITHIN);
            assert!(
                matches!(heard, Err(TryRecvError::IpcError(IpcError::Disconnected))),
                "{NOTICED_WITHIN:?} after the child ended, the channel on which it reports \
                 has not closed: the launcher holds the child's sending end itself"
            );
        }

        /// What the launcher sends to a child on the first channel is on that child's account in
        /// the `ipc-channel` fork (issue #772): shared memory that the child does not take is
        /// bounded there. The regions are one piece of memory, counted once for each message.
        #[test]
        fn what_is_sent_on_the_first_channel_counts_for_the_child() {
            const FIT: u64 = 4;
            let size = MOST_SHARED_IN_TRANSIT_TO_A_CHILD / FIT;
            let region = IpcSharedMemory::from_byte(0, size as usize);
            let meeting = Meeting::<IpcSharedMemory>::new().expect("the three ends can be made");
            for _ in 0..FIT {
                let sent = meeting.to_child.send(ToChild::Payload(region.clone()));
                sent.expect("as much as may wait for a child");
            }
            let refused = meeting.to_child.send(ToChild::Payload(region.clone()));
            assert!(refused.is_err(), "more than may wait for a child was sent");
        }

        #[test]
        fn a_token_is_three_different_numbers() {
            assert_eq!(parse("inherited:1a4,2f0,2f4"), Some((0x1a4, 0x2f0, 0x2f4)));
            assert_eq!(parse("inherited:1a4,1a4,2f4"), None);
            assert_eq!(parse("inherited:1a4,2f0,1a4"), None);
            assert_eq!(parse("inherited:1a4,2f0,2f0"), None);
            assert_eq!(parse("inherited:1a4"), None);
            assert_eq!(parse("inherited:,2f0,2f4"), None);
            assert_eq!(parse("inherited:xyz,2f0,2f4"), None);
            assert_eq!(parse("inherited:1a4,2f0,2f4,2f8"), None);
            // Two numbers, as a build from before issue #271 passes them.
            assert_eq!(parse("inherited:1a4,2f0"), None);
            // The name of a meeting point, as the other systems and older builds pass it.
            assert_eq!(parse("7c0f7b9e-1c3a-4a0f-9f5e-0a1b2c3d4e5f"), None);
        }
    }
}

pub(crate) use system::{Meeting, connect};
