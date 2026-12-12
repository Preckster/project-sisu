// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the launcher and a child say to each other, in the order in which they say it.
//!
//! The child makes the connection, so that it needs no name for the launcher but the one on its
//! command line. The launcher's messages to the child travel on a second channel. On Windows
//! the launcher makes that one too, before it starts the child, and the child inherits its
//! receiving end (issue #271): a child that is locked down can make no channel itself, and is
//! to ask for none in order to start. Elsewhere the child makes it and sends its sending end
//! in its first message. The module `first_channel` is where the systems differ.

use ipc_channel::ipc::IpcSender;
use serde::{Deserialize, Serialize};

use crate::kind::{ChildKind, Confinement};

/// From the launcher to the child.
#[derive(Deserialize, Serialize)]
#[serde(bound = "P: Serialize + for<'a> Deserialize<'a>")]
pub(crate) enum ToChild<P> {
    /// What the child is, and whether it is to lock itself down before it goes on.
    Begin {
        kind: ChildKind,
        confinement: Confinement,
    },
    /// What the child is to run. It is sent after the lockdown has been entered, if there is one.
    Payload(P),
}

/// From the child to the launcher.
#[derive(Deserialize, Serialize)]
#[serde(bound = "P: Serialize + for<'a> Deserialize<'a>")]
pub(crate) enum FromChild<P> {
    /// The first message: the child is there. Where the child made the channel on which it is
    /// to be told things, this is its sending end; where the child inherited that channel from
    /// the launcher (Windows), there is nothing to send.
    Connected(Option<IpcSender<ToChild<P>>>),
    /// The child has entered its lockdown. Sent only when the child was to be locked down.
    LockedDown,
    /// The last message: the child has set itself up and is about to run its payload.
    Started,
    /// The child could not go on, and says why. It ends after sending this.
    Failed(String),
}
