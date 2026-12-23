// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The answers that the network keeps for preloads until a request uses them
//! (<https://html.spec.whatwg.org/multipage/#preload>), and the bounds on them.
//!
//! HTML keeps these in a map of the document, so they go with the document. Neither HTML nor
//! Fetch bounds the map, and neither Firefox (`PreloadService`, a member of the document) nor
//! Chromium (the preloads of a document's `ResourceFetcher`) bounds it in number or in size; HTML
//! lets a user agent limit what is otherwise unconstrained. Here the map is in the network, which
//! is told when a page goes ([`PreloadStore::forget_page`]), and it is bounded for each page and
//! for all pages together. The oldest goes first. A request that names a preload which is gone
//! fetches the address as if there had been none.
//!
//! A preload and the end of its page reach the network on different channels, so a preload can
//! arrive after its page was forgotten. The network remembers the pages that went last and keeps
//! nothing for them.

use std::collections::VecDeque;

use net_traits::request::{PreloadEntry, PreloadId};
use net_traits::response::{Response, ResponseBody};
use servo_base::id::PipelineId;

/// The most preloads that are kept for one page.
pub const MOST_PRELOADS_OF_A_PAGE: usize = 256;
/// The most bytes of answers that are kept for one page.
pub const MOST_PRELOAD_BYTES_OF_A_PAGE: usize = 64 * 1024 * 1024;
/// The most preloads that are kept for all pages together. The page that a request is for is what
/// the process that sends it says, so the bounds for a page alone would not hold against a process
/// that names many.
pub const MOST_PRELOADS: usize = 2048;
/// The most bytes of answers that are kept for all pages together.
pub const MOST_PRELOAD_BYTES: usize = 256 * 1024 * 1024;
/// How many of the pages that are gone are remembered, the last ones. A preload that is late is
/// behind the end of its page by moments, not by this many other pages.
pub const MOST_FORGOTTEN_PAGES: usize = 1024;

struct Kept {
    id: PreloadId,
    page: Option<PipelineId>,
    /// The size of the answer, once it is here and is kept.
    bytes: usize,
    entry: PreloadEntry,
}

/// Whether a request waits for the answer of `entry`, which then holds nothing.
fn is_awaited(entry: &PreloadEntry) -> bool {
    entry
        .on_response_available
        .as_ref()
        .is_some_and(|sender| !sender.is_closed())
}

/// The bytes that `response` holds: its body, and the headers, addresses and certificate chain
/// of each copy of them. A filtered response has its own copies besides those of its internal
/// response, and shares the body with it or has none.
fn size_of_answer(response: &Response) -> usize {
    let body = match &*response.actual_response().body.lock() {
        ResponseBody::Empty => 0,
        ResponseBody::Receiving(bytes) | ResponseBody::Done(bytes) => bytes.len(),
    };
    let copies: usize = std::iter::successors(Some(response), |response| {
        response.internal_response.as_deref()
    })
    .map(size_beside_body)
    .sum();
    body + copies
}

fn size_beside_body(response: &Response) -> usize {
    let headers: usize = response
        .headers
        .iter()
        .map(|(name, value)| name.as_str().len() + value.len())
        .sum();
    let addresses: usize = response.url_list.iter().map(|url| url.as_str().len()).sum();
    let certificates: usize = response
        .tls_security_info
        .iter()
        .flat_map(|info| &info.certificate_chain_der)
        .map(Vec::len)
        .sum();
    headers + addresses + certificates
}

/// The preloads of all pages, the oldest first.
#[derive(Default)]
pub struct PreloadStore {
    kept: Vec<Kept>,
    /// The last [`MOST_FORGOTTEN_PAGES`] pages that are gone, the oldest first.
    forgotten: VecDeque<PipelineId>,
}

impl PreloadStore {
    /// A preload of `page` has begun; its answer will be kept under `id`, unless the page is
    /// gone already.
    pub fn insert(&mut self, page: Option<PipelineId>, id: PreloadId, entry: PreloadEntry) {
        self.remove(&id);
        if page.is_some_and(|page| self.forgotten.contains(&page)) {
            return;
        }
        self.kept.push(Kept {
            id,
            page,
            bytes: 0,
            entry,
        });
        self.keep_within_bounds(page);
    }

    /// The answer of the preload `id` is here. A request that waits for it gets it; otherwise it
    /// is kept, if it is not too large and the preload was not forgotten meanwhile.
    pub fn receive(&mut self, id: &PreloadId, response: Response) {
        let Some(index) = self.kept.iter().position(|kept| kept.id == *id) else {
            return;
        };
        let kept = &mut self.kept[index];
        if is_awaited(&kept.entry) {
            kept.entry.with_response(response);
            return;
        }
        let bytes = size_of_answer(&response);
        if bytes > MOST_PRELOAD_BYTES_OF_A_PAGE {
            self.kept.remove(index);
            return;
        }
        kept.bytes = bytes;
        kept.entry.on_response_available = None;
        kept.entry.with_response(response);
        let page = kept.page;
        self.keep_within_bounds(page);
    }

    /// The preload `id`, if it is still kept.
    pub fn get_mut(&mut self, id: &PreloadId) -> Option<&mut PreloadEntry> {
        self.kept
            .iter_mut()
            .find(|kept| kept.id == *id)
            .map(|kept| &mut kept.entry)
    }

    /// A request has used the preload `id`.
    pub fn remove(&mut self, id: &PreloadId) {
        self.kept.retain(|kept| kept.id != *id);
    }

    /// The page `page` is gone, and its preloads with it.
    pub fn forget_page(&mut self, page: PipelineId) {
        self.kept.retain(|kept| kept.page != Some(page));
        self.forgotten.push_back(page);
        if self.forgotten.len() > MOST_FORGOTTEN_PAGES {
            self.forgotten.pop_front();
        }
    }

    /// How many preloads are kept for all pages, and how many bytes of answers.
    pub fn total(&self) -> (usize, usize) {
        let bytes = self.kept.iter().map(|kept| kept.bytes).sum();
        (self.kept.len(), bytes)
    }

    fn keep_within_bounds(&mut self, page: Option<PipelineId>) {
        self.drop_oldest(
            |kept| kept.page == page,
            MOST_PRELOADS_OF_A_PAGE,
            MOST_PRELOAD_BYTES_OF_A_PAGE,
        );
        self.drop_oldest(|_| true, MOST_PRELOADS, MOST_PRELOAD_BYTES);
    }

    /// Forget the oldest preloads that `of` names until they are within both bounds. One that a
    /// request waits for stays: its answer is used as soon as it is here, and forgetting it would
    /// fetch the address twice.
    fn drop_oldest(&mut self, of: impl Fn(&Kept) -> bool, most: usize, most_bytes: usize) {
        loop {
            let (count, bytes) = self
                .kept
                .iter()
                .filter(|kept| of(kept))
                .fold((0, 0), |(count, bytes), kept| {
                    (count + 1, bytes + kept.bytes)
                });
            let too_many = count > most;
            if !too_many && bytes <= most_bytes {
                return;
            }
            let Some(oldest) = self.kept.iter().position(|kept| {
                of(kept) && !is_awaited(&kept.entry) && (too_many || kept.bytes > 0)
            }) else {
                return;
            };
            self.kept.remove(oldest);
        }
    }
}
