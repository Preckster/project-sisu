// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rules that the first process applies to what a content process says to the embedder: the
//! clipboard is read only after the user did something, and a document that is named as the one
//! that reads the clipboard or asks for a permission is one whose site the process holds.
//!
//! The channel to the embedder is a callback, not a sender, so it has no gate of its own; the
//! rule runs in the callback (`ScriptToEmbedderChan::new_checked` in `servo-embedder-traits`),
//! on the router thread of the first process, which is where the gate's thread is for the others.

use std::sync::Arc;

use embedder_traits::{ClipboardReader, EmbedderMsg, PermissionAnswer, PermissionSource};

use crate::Refused;
use crate::record::{ProcessRecord, USER_ACTION_WINDOW};

pub const CHANNEL: &str = "embedder";

/// **Check 5, the clipboard.** A process may ask for the text on the clipboard only within
/// [`USER_ACTION_WINDOW`] of an input event of the user that the constellation forwarded to it.
/// Without that a page could read what the user copied in another program, at any time.
///
/// This is all that is checked of `ClipboardReader::Person`: the process says that the person
/// reads, and the window then does not ask (`preck/shell/src/engine.rs`). That is believed, and
/// the 5 seconds are all that bound it (F3 of the design note).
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

/// **Check 11, the document that asks.** A request for a permission, and a read of the clipboard
/// for a page, name the document that asks by its origin, as text, and the window looks the
/// stored answer up by that text: "always allow" for a site is an answer for that site. A
/// process may name only an origin whose site it holds, in the form that the web serialises it
/// (an opaque origin, `null`, names no site). Without this a content process could ask in the
/// name of another site and be given the answer that the person stored for it.
fn document_that_asks(
    record: &ProcessRecord,
    message: &'static str,
    source: &PermissionSource,
) -> Result<(), Refused> {
    if record.holds_site_of_serialised_origin(&source.origin) {
        return Ok(());
    }
    let sites = record.sites();
    Err(Refused::new(
        message,
        format!(
            "it asked in the name of the document {:?}, whose site it does not hold (it holds {})",
            source.origin,
            if sites.is_empty() {
                "none".to_owned()
            } else {
                sites.join(", ")
            }
        ),
    ))
}

/// Whether `record`'s process may send `message` to the embedder.
///
/// This one has a wildcard arm: `EmbedderMsg` has thirty-odd kinds, a part of them behind
/// features of the engine, and only the clipboard read and the two that name a document are
/// checked. The table of `docs/design/process-broker.md` lists what is not.
pub fn check(record: &ProcessRecord, message: &EmbedderMsg) -> Result<(), Refused> {
    match message {
        EmbedderMsg::GetClipboardText(_, reader, _) => {
            clipboard_read(record)?;
            match reader {
                ClipboardReader::Person => Ok(()),
                ClipboardReader::Page(source) => {
                    document_that_asks(record, "GetClipboardText", source)
                },
            }
        },
        EmbedderMsg::RequestPermission(_, _, source, _) => {
            document_that_asks(record, "RequestPermission", source)
        },
        _ => Ok(()),
    }
}

/// Answer a message that was not passed on: a clipboard read gets an error, and a request for a
/// permission gets `NotNow` (this request is refused and the document remembers nothing).
pub fn answer_refusal(message: EmbedderMsg, reason: &str) {
    match message {
        EmbedderMsg::GetClipboardText(_, _, callback) => {
            let _ = callback.send(Err(format!("refused by the broker: {reason}")));
        },
        EmbedderMsg::RequestPermission(_, _, _, callback) => {
            let _ = callback.send(PermissionAnswer::NotNow);
        },
        _ => {},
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
