// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::thread;

use net_traits::blob_url_store::{BlobResolver, UrlWithBlobClaim};
use net_traits::filemanager_thread::{FileManagerThreadMsg, GetTokenForFileReply};
use net_traits::{CoreResourceMsg, ResourceThreads};
use servo_base::generic_channel::channel;
use servo_url::{ImmutableOrigin, ServoUrl};
use uuid::Uuid;

/// A claim on a blob address, made as a content process makes one (`BlobResolver`): the file
/// manager answers with `token`, and the process writes `origin` into the claim.
pub fn claim_on(address: &ServoUrl, origin: ImmutableOrigin, token: Uuid) -> UrlWithBlobClaim {
    let (to_the_file_manager, requests) = channel::<CoreResourceMsg>().expect("a channel");
    thread::spawn(move || {
        if let Ok(CoreResourceMsg::ToFileManager(FileManagerThreadMsg::GetTokenForFile(_, reply))) =
            requests.recv()
        {
            let (revoke_sender, _) = channel::<CoreResourceMsg>().expect("a channel");
            let (refresh_sender, _) = channel::<CoreResourceMsg>().expect("a channel");
            let _ = reply.send(GetTokenForFileReply {
                token: Some(token),
                revoke_sender,
                refresh_sender,
            });
        }
    });
    let resource_threads = ResourceThreads::new(to_the_file_manager);
    let guard = BlobResolver {
        origin,
        resource_threads: &resource_threads,
    }
    .acquire_blob_token_for(address)
    .expect("a token for a blob address");
    UrlWithBlobClaim::new(address.clone(), Some(guard))
}
