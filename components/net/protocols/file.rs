/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::fs::File;
use std::future::{Future, ready};
use std::io::{BufReader, Seek, SeekFrom};
use std::pin::Pin;

use headers::{ContentLength, ContentRange, ContentType, HeaderMapExt};
use http::{Method, header};
use net_traits::filemanager_thread::RelativePos;
use net_traits::request::Request;
use net_traits::response::{Response, ResponseBody};
use net_traits::{NetworkError, ResourceFetchTiming};
use tokio::sync::mpsc::unbounded_channel;

use crate::byte_range::ByteRange;
use crate::door::Refusal;
use crate::fetch::methods::{DoneChannel, FetchContext};
use crate::filemanager_thread::FILE_CHUNK_SIZE;
use crate::local_directory_listing;
use crate::protocols::{
    ProtocolHandler, partial_content, range_network_error,
};

#[derive(Default)]
pub struct FileProtocolHander {}

impl ProtocolHandler for FileProtocolHander {
    fn load<'a>(
        &'a self,
        request: &'a mut Request,
        done_chan: &mut DoneChannel,
        context: &FetchContext,
    ) -> Pin<Box<dyn Future<Output = Response> + Send + 'a>> {
        let url = request.current_url();

        if request.method != Method::GET {
            return Box::pin(ready(Response::network_error(NetworkError::InvalidMethod)));
        }
        // Windows connects to the computer that such an address names (rule XP16 of
        // `docs/design/proxy.md`), so it is refused before the path is looked at.
        if url.host().is_some() && !context.state.road().proxy.is_direct() {
            let why = Refusal::FileOfAnotherComputer.to_string();
            return Box::pin(ready(Response::network_error(NetworkError::HttpError(why))));
        }

        let response = if let Ok(file_path) = url.to_file_path() {
            if file_path.is_dir() {
                return Box::pin(async move {
                    local_directory_listing::fetch(request, url, file_path).await
                });
            }

            if let Ok(file) = File::open(&file_path) {
                // Get range bounds (if any) and try to seek to the requested offset.
                // If seeking fails, bail out with a NetworkError.
                let file_size = match file.metadata() {
                    Ok(metadata) => Some(metadata.len()),
                    Err(_) => None,
                };

                let mut response =
                    Response::new(url, ResourceFetchTiming::new(request.timing_type()));

                // The first and the last byte asked for, if the request has a range.
                let part = if request.headers.contains_key(header::RANGE) {
                    let Some(part) = ByteRange::of_local_request(&request.headers)
                        .zip(file_size)
                        .and_then(|(range, size)| range.within(size))
                    else {
                        return Box::pin(ready(range_network_error()));
                    };
                    Some(part)
                } else {
                    None
                };
                let range = part.map_or_else(RelativePos::full_range, |(first, last)| {
                    RelativePos::from_opts(Some(first as i64), Some(last as i64))
                });
                let mut reader = BufReader::with_capacity(FILE_CHUNK_SIZE, file);
                if reader.seek(SeekFrom::Start(range.start as u64)).is_err() {
                    return Box::pin(ready(Response::network_error(NetworkError::InvalidMethod)));
                }

                if let Some((first, last)) = part {
                    partial_content(&mut response);
                    response
                        .headers
                        .typed_insert(ContentLength(last - first + 1));
                    if let Ok(content_range) = ContentRange::bytes(first..=last, file_size) {
                        response.headers.typed_insert(content_range);
                    }
                } else if let Some(size) = file_size {
                    response.headers.typed_insert(ContentLength(size));
                }

                // Set Content-Type header.
                let mime = mime_guess::from_path(&file_path).first_or_octet_stream();
                response.headers.typed_insert(ContentType::from(mime));

                // Setup channel to receive cross-thread messages about the file fetch
                // operation.
                let (mut done_sender, done_receiver) = unbounded_channel();
                *done_chan = Some((done_sender.clone(), done_receiver));

                *response.body.lock() = ResponseBody::Receiving(vec![]);

                context.filemanager.fetch_file_in_chunks(
                    &mut done_sender,
                    reader,
                    response.body.clone(),
                    context.cancellation_listener.clone(),
                    range,
                );

                response
            } else {
                Response::network_error(NetworkError::ResourceLoadError(
                    "Opening file failed".into(),
                ))
            }
        } else {
            Response::network_error(NetworkError::ResourceLoadError(
                "Constructing file path failed".into(),
            ))
        };

        Box::pin(ready(response))
    }
}
