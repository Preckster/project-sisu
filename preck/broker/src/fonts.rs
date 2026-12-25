// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process may say to the font service (check 32, F5 of
//! `docs/design/process-broker.md`).
//!
//! The font service is a thread of the first process. It reads the list of the system's fonts,
//! reads their files, and asks `Paint` for the keys with which WebRender names a font. Every
//! content process was given a copy of the same sending end, and the service read each message
//! without asking who sent it. What a process taken over could do with it:
//!
//! * **`Exit`** stops the service for every process: no text is drawn again.
//! * **`GetFontData`** and **`GetFontInstance`** name a system font by an identifier, which on
//!   most systems is the path of the font's file. The service read the file at any path that the
//!   process wrote and sent it its bytes, or had WebRender load it. That is a read of any file that
//!   the first process can read, and a parse of it by FreeType in the first process. The service
//!   itself now refuses an identifier that it never named in an answer (see
//!   `SystemFontService::known_local_fonts`).
//! * **`GetFontInstance`** with the identifier of a web font **panicked the service's thread**
//!   (`unreachable!`), which ends every font of the browser.
//! * **The keys** (`GetFontKey`, `GetFontInstanceKey`, `PrefetchFontKeys`, `GetFontInstance`) are
//!   made for a window, a painter. A key for a window that the process holds no page of is a key
//!   of another window's namespace, and the service keeps a list of free keys for every painter
//!   that a process names (a number of 32 bits): the memory of the first process.
//! * **The number of them.** Each different instance of a font is kept by the service and given
//!   to WebRender for ever.
//! * **`CollectMemoryReport`** is the first process's own: it makes the service send a report to
//!   a sender that the message carries.
//!
//! Each rule has no wildcard arm.

use std::sync::Arc;

use fonts_traits::{FontIdentifier, ProcessFontRequest, SystemFontServiceMessage};
use paint_api::{unused_font_instance_key, unused_font_key};
use servo_base::generic_channel::{self, GenericSender};
use servo_base::id::PainterId;

use crate::Refused;
use crate::record::{MOST_FONT_VARIATIONS, ProcessRecord};

pub const CHANNEL: &str = "fonts";

/// **Check 32, what is not a content process's to send.**
fn first_process_only(message: &'static str) -> Result<(), Refused> {
    Err(Refused::new(
        message,
        "only the first process sends this message".to_owned(),
    ))
}

/// **Check 32, the window of a key.** A process may ask for keys of the painter (the window's) of
/// a page that it holds, and no other.
fn painter_held(
    record: &ProcessRecord,
    message: &'static str,
    painter: PainterId,
) -> Result<(), Refused> {
    if record.holds_painter(painter) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!("it asked for the fonts of {painter}, a window that it holds no page of"),
    )
    // A service worker asks for the window of the page that registered it (check 50).
    .asked_by_a_page_if(record.service_worker_outlived_painter(painter)))
}

/// What the rule would do with `message`, with nothing used up: [`rule`] is what passes it on.
///
/// `GetFontTemplates` and `Ping` are what a content process sends it all the time, and pass: the
/// answer to the first names fonts that the system has, which every page can use by their names.
/// `GetFontData` passes as well, with the identifier unchecked: the service reads only the file
/// of a font that it named itself, and answers `None` for any other.
pub fn check(record: &ProcessRecord, message: &SystemFontServiceMessage) -> Result<(), Refused> {
    match message {
        SystemFontServiceMessage::GetFontTemplates(..) => Ok(()),
        SystemFontServiceMessage::GetFontInstance(painter, identifier, _, _, _, variations, _) => {
            painter_held(record, "GetFontInstance", *painter)?;
            match identifier {
                FontIdentifier::Local(_) => {},
                FontIdentifier::Web(_) | FontIdentifier::ArrayBuffer(_) => {
                    return Err(Refused::new(
                        "GetFontInstance",
                        "it asked for an instance of a font that is not a system font, which the \
                         service does not make (the page's own process does)"
                            .to_owned(),
                    ));
                },
            }
            if variations.len() > MOST_FONT_VARIATIONS {
                return Err(Refused::asked_by_a_page(
                    "GetFontInstance",
                    format!(
                        "it named {} variations of a font, and may name {MOST_FONT_VARIATIONS}",
                        variations.len()
                    ),
                ));
            }
            Ok(())
        },
        SystemFontServiceMessage::GetFontData(..) => Ok(()),
        SystemFontServiceMessage::PrefetchFontKeys(painter) => {
            painter_held(record, "PrefetchFontKeys", *painter)
        },
        SystemFontServiceMessage::GetFontKey(painter, _) => {
            painter_held(record, "GetFontKey", *painter)
        },
        SystemFontServiceMessage::GetFontInstanceKey(painter, _) => {
            painter_held(record, "GetFontInstanceKey", *painter)
        },
        SystemFontServiceMessage::Ping => Ok(()),
        SystemFontServiceMessage::CollectMemoryReport(_) => {
            first_process_only("CollectMemoryReport")
        },
        SystemFontServiceMessage::Exit(_) => first_process_only("Exit"),
        // The number says which process is asking, so only the first process may write it.
        SystemFontServiceMessage::ForProcess(..) => first_process_only("ForProcess"),
        SystemFontServiceMessage::ProcessEnded(_) => first_process_only("ProcessEnded"),
    }
}

/// What a refused message that waits for an answer is answered with, so that the page goes on.
/// `Paint` answers a key for a painter that it does not know with a key of that painter's
/// namespace that no font has (`unused_font_key`); the answer here is the same, and a font that
/// is drawn with it draws nothing.
fn answer_refusal(message: SystemFontServiceMessage) {
    match message {
        SystemFontServiceMessage::GetFontInstance(painter, .., reply) |
        SystemFontServiceMessage::GetFontInstanceKey(painter, reply) => {
            let _ = reply.send(unused_font_instance_key(painter));
        },
        SystemFontServiceMessage::GetFontKey(painter, reply) => {
            let _ = reply.send(unused_font_key(painter));
        },
        SystemFontServiceMessage::GetFontTemplates(.., reply) => {
            let _ = reply.send(Vec::new());
        },
        SystemFontServiceMessage::GetFontData(_, reply) => {
            let _ = reply.send(None);
        },
        // Nothing waits for these, or what waits (an `Exit`) is not a content process's.
        SystemFontServiceMessage::PrefetchFontKeys(_) |
        SystemFontServiceMessage::CollectMemoryReport(_) |
        SystemFontServiceMessage::Exit(_) |
        SystemFontServiceMessage::Ping |
        // What is inside is not answered: no process that keeps the rules sends one.
        SystemFontServiceMessage::ForProcess(..) |
        SystemFontServiceMessage::ProcessEnded(_) => {},
    }
}

/// The rule of the gate of a content process's channel to the font service: the message goes on
/// if [`check`] allows it and the process has not used up what it may be given (the keys, the
/// different instances of fonts). A refusal is kept on the record, and a message that waits for an
/// answer gets one ([`answer_refusal`]).
pub fn rule(
    record: &Arc<ProcessRecord>,
    message: SystemFontServiceMessage,
) -> Option<SystemFontServiceMessage> {
    let refused = match check(record, &message) {
        Ok(()) => match &message {
            SystemFontServiceMessage::GetFontInstance(
                painter,
                identifier,
                size,
                options,
                platform_options,
                variations,
                _,
            ) => record
                .note_font_instance((
                    painter,
                    identifier,
                    size,
                    options,
                    platform_options,
                    variations,
                ))
                .err()
                .map(|reason| Refused::asked_by_a_page("GetFontInstance", reason)),
            SystemFontServiceMessage::GetFontKey(..) => record
                .note_font_key()
                .err()
                .map(|reason| Refused::asked_by_a_page("GetFontKey", reason)),
            SystemFontServiceMessage::GetFontInstanceKey(..) => record
                .note_font_instance_key()
                .err()
                .map(|reason| Refused::asked_by_a_page("GetFontInstanceKey", reason)),
            SystemFontServiceMessage::GetFontTemplates(..) |
            SystemFontServiceMessage::GetFontData(..) |
            SystemFontServiceMessage::PrefetchFontKeys(_) |
            SystemFontServiceMessage::CollectMemoryReport(_) |
            SystemFontServiceMessage::Exit(_) |
            SystemFontServiceMessage::Ping |
            SystemFontServiceMessage::ForProcess(..) |
            SystemFontServiceMessage::ProcessEnded(_) => None,
        },
        Err(refused) => Some(refused),
    };
    match refused {
        None => Some(message),
        Some(refused) => {
            record.turn_away(CHANNEL, &refused);
            answer_refusal(message);
            None
        },
    }
}

/// The first process cannot make the channel that the service answers into: the process has
/// chosen when, so the request is refused and answered, and the gate goes on (#532).
fn no_channel_for_a_key<T>(record: &ProcessRecord, message: SystemFontServiceMessage) -> Option<T> {
    record.refuse_asked(
        CHANNEL,
        "a font key",
        "the first process cannot make a channel for the key".to_owned(),
    );
    answer_refusal(message);
    None
}

/// Ask `service` for what a `message` that [`rule`] passed asks for, if the answer is a key that
/// painting's rule asks about (check 18): a key under which the process may then add a font or an
/// instance (`GetFontKey`, `GetFontInstanceKey`, #1028), or the instance of a system font
/// (`GetFontInstance`), with which its display lists may then draw text (#1238). The key is noted
/// on the record **before** the process has it, so that painting's rule knows it when the process
/// names it. Any other message is given back, to be passed on.
///
/// What the service answers by the process (which fonts it has named to it, and its instances) is
/// sent on with `process`, the number of this gate (#1357).
///
/// It waits for the service, on the gate's own thread: the service answers one request at a time
/// in any case, and a thread for each request would need a bound that an honest page could reach.
///
/// The service adds the instance of a system font to painting itself, so the process is given no
/// right to add or delete anything under its key.
pub(crate) fn note_given_key(
    process: u64,
    record: &ProcessRecord,
    service: &GenericSender<SystemFontServiceMessage>,
    message: SystemFontServiceMessage,
) -> Option<SystemFontServiceMessage> {
    match message {
        SystemFontServiceMessage::GetFontKey(painter, reply) => {
            let Some((sender, receiver)) = generic_channel::channel() else {
                return no_channel_for_a_key(
                    record,
                    SystemFontServiceMessage::GetFontKey(painter, reply),
                );
            };
            service
                .send(SystemFontServiceMessage::GetFontKey(painter, sender))
                .ok()?;
            // No answer: the service is gone, and dropping `reply` says so.
            let key = receiver.recv().ok()?;
            record.hold_font_key(key);
            let _ = reply.send(key);
        },
        SystemFontServiceMessage::GetFontInstanceKey(painter, reply) => {
            let Some((sender, receiver)) = generic_channel::channel() else {
                return no_channel_for_a_key(
                    record,
                    SystemFontServiceMessage::GetFontInstanceKey(painter, reply),
                );
            };
            service
                .send(SystemFontServiceMessage::GetFontInstanceKey(
                    painter, sender,
                ))
                .ok()?;
            let key = receiver.recv().ok()?;
            record.hold_font_instance_key(key);
            let _ = reply.send(key);
        },
        SystemFontServiceMessage::GetFontInstance(
            painter,
            identifier,
            size,
            options,
            platform_options,
            variations,
            reply,
        ) => {
            let Some((sender, receiver)) = generic_channel::channel() else {
                return no_channel_for_a_key(
                    record,
                    SystemFontServiceMessage::GetFontInstance(
                        painter,
                        identifier,
                        size,
                        options,
                        platform_options,
                        variations,
                        reply,
                    ),
                );
            };
            service
                .send(SystemFontServiceMessage::ForProcess(
                    process,
                    ProcessFontRequest::GetFontInstance(
                        painter,
                        identifier,
                        size,
                        options,
                        platform_options,
                        variations,
                        sender,
                    ),
                ))
                .ok()?;
            // No answer: the service does not make this instance, and dropping `reply` says so.
            let key = receiver.recv().ok()?;
            record.hold_system_font_instance(key);
            let _ = reply.send(key);
        },
        SystemFontServiceMessage::GetFontTemplates(descriptor, family, reply) => {
            return Some(SystemFontServiceMessage::ForProcess(
                process,
                ProcessFontRequest::GetFontTemplates(descriptor, family, reply),
            ));
        },
        SystemFontServiceMessage::GetFontData(identifier, result_sender) => {
            return Some(SystemFontServiceMessage::ForProcess(
                process,
                ProcessFontRequest::GetFontData(identifier, result_sender),
            ));
        },
        message => return Some(message),
    }
    record.note_passed(CHANNEL);
    None
}
