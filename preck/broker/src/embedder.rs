// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rule that the first process applies to what a content process says to the embedder: the
//! clipboard is read only after the user did something.
//!
//! The channel to the embedder is a callback, not a sender, so it has no gate of its own; the
//! rule runs in the callback (`ScriptToEmbedderChan::new_checked` in `servo-embedder-traits`),
//! on the router thread of the first process, which is where the gate's thread is for the others.

use std::sync::Arc;

use embedder_traits::EmbedderMsg;

use crate::Refused;
use crate::record::{ProcessRecord, USER_ACTION_WINDOW};

pub const CHANNEL: &str = "embedder";

/// **Check 5, the clipboard.** A process may ask for the text on the clipboard only within
/// [`USER_ACTION_WINDOW`] of an input event of the user that the constellation forwarded to it.
/// Without that a page could read what the user copied in another program, at any time.
fn clipboard_read(record: &ProcessRecord) -> Result<(), Refused> {
    if record.user_acted_within(USER_ACTION_WINDOW) {
        return Ok(());
    }
    Err(Refused::new(
        "GetClipboardText",
        format!(
            "it asked for the clipboard, and the user has done nothing to it in the last {} s",
            USER_ACTION_WINDOW.as_secs()
        ),
    ))
}

/// Whether `record`'s process may send `message` to the embedder.
///
/// This one has a wildcard arm: `EmbedderMsg` has thirty-odd kinds, a part of them behind
/// features of the engine, and only the clipboard read is checked. The table of
/// `docs/design/process-broker.md` lists what is not.
pub fn check(record: &ProcessRecord, message: &EmbedderMsg) -> Result<(), Refused> {
    match message {
        EmbedderMsg::GetClipboardText(..) => clipboard_read(record),
        _ => Ok(()),
    }
}

/// Answer a message that was not passed on: a clipboard read gets an error, and what is waiting
/// for the text goes on.
pub fn answer_refusal(message: EmbedderMsg, reason: &str) {
    if let EmbedderMsg::GetClipboardText(_, callback) = message {
        let _ = callback.send(Err(format!("refused by the broker: {reason}")));
    }
}

/// Check `message` and pass it on, or refuse it, record the refusal and answer it.
pub fn rule(record: &Arc<ProcessRecord>, message: EmbedderMsg) -> Option<EmbedderMsg> {
    match check(record, &message) {
        Ok(()) => Some(message),
        Err(refused) => {
            record.refuse(CHANNEL, refused.message, refused.reason.clone());
            answer_refusal(message, &refused.reason);
            None
        },
    }
}
