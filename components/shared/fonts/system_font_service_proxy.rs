/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use malloc_size_of_derive::MallocSizeOf;
use profile_traits::mem::ReportsChan;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::GenericSender;
use servo_base::id::PainterId;
use style::values::computed::font::SingleFontFamily;
use webrender_api::units::Au;
use webrender_api::{
    FontInstanceKey, FontInstanceOptions, FontInstancePlatformOptions, FontKey, FontVariation,
};

use crate::{FontDataAndIndex, FontDescriptor, FontIdentifier, FontTemplate, LocalFontIdentifier};

/// Commands that the `FontContext` sends to the `SystemFontService`.
#[derive(Debug, Deserialize, MallocSizeOf, Serialize)]
pub enum SystemFontServiceMessage {
    GetFontTemplates(
        Option<FontDescriptor>,
        SingleFontFamily,
        GenericSender<Vec<FontTemplate>>,
    ),
    GetFontInstance(
        PainterId,
        FontIdentifier,
        Au,
        FontInstanceOptions,
        FontInstancePlatformOptions,
        Vec<FontVariation>,
        GenericSender<FontInstanceKey>,
    ),
    /// Ask for the bytes of a system font's file, so that the process that asks does not have
    /// to open the file itself. The answer is `None` if the service could not read the file.
    GetFontData(LocalFontIdentifier, GenericSender<Option<FontDataAndIndex>>),
    PrefetchFontKeys(PainterId),
    GetFontKey(PainterId, GenericSender<FontKey>),
    GetFontInstanceKey(PainterId, GenericSender<FontInstanceKey>),
    CollectMemoryReport(ReportsChan),
    Exit(GenericSender<()>),
    Ping,
    /// A message of one content process, with the number that the first process gave that
    /// process's channel. The first process's gate puts it around what it passes on; a content
    /// process may not send it. A message without it is the first process's own.
    ForProcess(u64, ProcessFontRequest),
    /// The channel of the process with this number has closed: what the service holds for it
    /// goes. Only the first process sends it.
    ProcessEnded(u64),
}

/// The requests that the service answers by the process that asks, as they are inside
/// [`SystemFontServiceMessage::ForProcess`]. A type of its own: a content process's message is
/// decoded before the gate reads it, so a message must not be able to hold another of its kind,
/// to any depth, and overflow the stack of the thread that decodes it.
#[derive(Debug, Deserialize, MallocSizeOf, Serialize)]
pub enum ProcessFontRequest {
    /// [`SystemFontServiceMessage::GetFontTemplates`].
    GetFontTemplates(
        Option<FontDescriptor>,
        SingleFontFamily,
        GenericSender<Vec<FontTemplate>>,
    ),
    /// [`SystemFontServiceMessage::GetFontInstance`].
    GetFontInstance(
        PainterId,
        FontIdentifier,
        Au,
        FontInstanceOptions,
        FontInstancePlatformOptions,
        Vec<FontVariation>,
        GenericSender<FontInstanceKey>,
    ),
    /// [`SystemFontServiceMessage::GetFontData`].
    GetFontData(LocalFontIdentifier, GenericSender<Option<FontDataAndIndex>>),
}

#[derive(Clone, Deserialize, Serialize)]
pub struct SystemFontServiceProxySender(pub GenericSender<SystemFontServiceMessage>);
