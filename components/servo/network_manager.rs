/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::collections::HashSet;
use std::sync::mpsc::{Receiver, channel};

use http::header::{IF_RANGE, RANGE};
use http::{HeaderMap, HeaderValue};
use net::download::{DownloadEvent, DownloadHead};
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    CredentialsMode, Referrer, RequestBuilder, RequestId, RequestPurpose, ServiceWorkersMode,
};
use net_traits::{
    CoreResourceMsg, CoreResourceThread, FetchChannels, FetchResponseMsg, ResourceThreads,
};
use servo_base::generic_channel::{self, GenericCallback};
use servo_constellation_traits::EmbedderToConstellationMessage;
use servo_url::ServoUrl;
use url::Url;

use crate::proxies::ConstellationProxy;

#[derive(Clone, Debug, PartialEq)]
pub struct CacheEntry {
    key: String,
}

impl CacheEntry {
    pub fn new(key: String) -> Self {
        Self { key }
    }

    pub fn key(&self) -> &str {
        &self.key
    }
}

/// Provides APIs for managing network-related state.
///
/// `NetworkManager` is responsible for data owned by the networking layer,
/// such as the HTTP cache. This data is not considered site data and is
/// therefore intentionally separate from `SiteDataManager`.
pub struct NetworkManager {
    public_resource_threads: ResourceThreads,
    private_resource_threads: ResourceThreads,
    constellation_proxy: ConstellationProxy,
}

impl NetworkManager {
    pub(crate) fn new(
        public_resource_threads: ResourceThreads,
        private_resource_threads: ResourceThreads,
        constellation_proxy: ConstellationProxy,
    ) -> Self {
        Self {
            public_resource_threads,
            private_resource_threads,
            constellation_proxy,
        }
    }

    /// Returns cache entries currently stored in the HTTP cache.
    ///
    /// The returned list contains one [`CacheEntry`] per unique cache key
    /// (URL) for which the networking layer currently maintains cached
    /// responses.
    ///
    /// Both public and private browsing contexts are included in the result.
    ///
    /// Note: The networking layer currently only implements an in-memory HTTP
    /// cache. Support for an on-disk cache is under development.
    pub fn cache_entries(&self) -> Vec<CacheEntry> {
        let public_entries = self.public_resource_threads.cache_entries();
        let private_entries = self.private_resource_threads.cache_entries();

        let unique_keys: HashSet<String> = public_entries
            .into_iter()
            .chain(private_entries)
            .map(|entry| entry.key)
            .collect();

        unique_keys.into_iter().map(CacheEntry::new).collect()
    }

    /// Clears the network (HTTP) cache.
    ///
    /// This removes all cached network responses maintained by the networking
    /// layer for both public and private browsing contexts.
    ///
    /// Note: The networking layer currently only implements an in-memory HTTP
    /// cache. Support for an on-disk cache is under development.
    pub fn clear_cache(&self) {
        self.public_resource_threads.clear_cache();
        self.private_resource_threads.clear_cache();
    }

    /// Set the network online state. This controls the value of [`navigator.onLine`]
    /// and may fire `online` and `offline` events in web content.
    ///
    /// [`navigator.onLine`]: https://html.spec.whatwg.org/multipage/#dom-navigator-online
    pub fn set_online_state(&self, online: bool) {
        self.constellation_proxy
            .send(EmbedderToConstellationMessage::SetNetworkOnlineState(
                online,
            ));
    }

    /// Stores the http cache to disk.
    pub fn store_http_cache_to_disk(&self) {
        let (sender, receiver) = generic_channel::channel().unwrap();
        self.constellation_proxy
            .send(EmbedderToConstellationMessage::StoreCacheToDisk(sender));
        let _ = receiver.recv();
    }
}

/// A file on its way that the embedder asked for. Dropping it stops the transfer.
pub struct FetchedDownload {
    pub events: Receiver<DownloadEvent>,
    core: CoreResourceThread,
    id: RequestId,
}

impl Drop for FetchedDownload {
    /// At once, and not at the next chunk, which a server may never send.
    fn drop(&mut self) {
        let _ = self.core.send(CoreResourceMsg::Cancel(vec![self.id]));
    }
}

/// A file that the embedder asks for itself, as a download (`NetworkManager::fetch_download`):
/// to resume one that stopped, or to start one again.
#[derive(Clone, Debug)]
pub struct DownloadFetch {
    pub url: Url,
    /// The page that the file was first asked from, if it is to be said again.
    pub referrer: Option<Url>,
    /// Ask for the file from this byte on (a range request), together with `validator`.
    pub from_byte: Option<u64>,
    /// The `ETag` or `Last-Modified` that the first answer gave: the file is only continued if it
    /// is still the same (`If-Range`).
    pub validator: Option<String>,
}

impl NetworkManager {
    /// Asks for a file, with the cookies that the site has for the address, and with nothing of
    /// any page. The answer arrives as events: first [`DownloadEvent::Answer`], then the bytes,
    /// then `Done` or `Failed`. Dropping the [`FetchedDownload`] stops the transfer. `Err` says that the
    /// address cannot be fetched this way (a `blob:` address).
    pub fn fetch_download(&self, fetch: DownloadFetch) -> Result<FetchedDownload, String> {
        let url = ServoUrl::from_url(fetch.url);
        let requested = url.to_string();
        let origin = url.origin();
        let claim = UrlWithBlobClaim::for_url(url)
            .map_err(|_| "a blob address cannot be fetched again".to_string())?;
        let referrer_text = fetch.referrer.as_ref().map(Url::to_string);
        let referrer = match fetch.referrer {
            Some(url) => Referrer::ReferrerUrl(ServoUrl::from_url(url)),
            None => Referrer::NoReferrer,
        };
        let mut headers = HeaderMap::new();
        if let Some(from) = fetch.from_byte {
            if let Ok(value) = HeaderValue::from_str(&format!("bytes={from}-")) {
                headers.insert(RANGE, value);
            }
            if let Some(value) = fetch
                .validator
                .as_deref()
                .and_then(|validator| HeaderValue::from_str(validator).ok())
            {
                headers.insert(IF_RANGE, value);
            }
        }
        // The request is the person's own and belongs to no page: its origin is the file's own, so
        // that nothing about it is cross-origin and the engine has no client to ask for one.
        let builder = RequestBuilder::new(None, claim, referrer)
            .origin(origin)
            .headers(headers)
            .credentials_mode(CredentialsMode::Include)
            .service_workers_mode(ServiceWorkersMode::None)
            .purpose(RequestPurpose::OwnDownload);
        let id = builder.id;

        let (events, receiver) = channel();
        let core = self.public_resource_threads.core_thread.clone();
        let mut answered = false;
        let callback = GenericCallback::new(move |message: Result<FetchResponseMsg, _>| {
            let event = match message {
                Ok(FetchResponseMsg::ProcessResponse(_, Ok(metadata))) => {
                    let metadata = metadata.metadata();
                    answered = true;
                    let none = HeaderMap::new();
                    let headers = metadata
                        .headers
                        .as_ref()
                        .map_or(&none, |headers| &**headers);
                    DownloadEvent::Answer(
                        DownloadHead::from_headers(
                            headers,
                            metadata.final_url.to_string(),
                            requested.clone(),
                            "GET".to_string(),
                            referrer_text.clone(),
                        ),
                        metadata.status.raw_code(),
                    )
                },
                Ok(FetchResponseMsg::ProcessResponse(_, Err(error))) => {
                    DownloadEvent::Failed(format!("{error:?}"))
                },
                Ok(FetchResponseMsg::ProcessResponseChunk(_, chunk)) if answered => {
                    DownloadEvent::Chunk(chunk)
                },
                Ok(FetchResponseMsg::ProcessResponseEOF(_, Ok(()), _)) => DownloadEvent::Done,
                Ok(FetchResponseMsg::ProcessResponseEOF(_, Err(error), _)) => {
                    DownloadEvent::Failed(format!("{error:?}"))
                },
                _ => return,
            };
            let _ = events.send(event);
        })
        .map_err(|error| format!("{error:?}"))?;
        core.send(CoreResourceMsg::Fetch(
            builder,
            FetchChannels::ResponseMsg(callback),
        ))
        .map_err(|error| format!("{error:?}"))?;
        Ok(FetchedDownload {
            events: receiver,
            core,
            id,
        })
    }
}
