/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use embedder_traits::{GenericEmbedderProxy, WebResourceRequest, WebResourceResponseMsg};
use log::error;
use net_traits::http_status::HttpStatus;
use net_traits::request::{Request, RequestMode, RequestPurpose};
use net_traits::response::{Response, ResponseBody};
use net_traits::{NetworkError, ResourceFetchTimingContainer};

use crate::download::is_navigation_of_a_tab;
use crate::embedder::NetToEmbedderMsg;

#[derive(Clone)]
pub struct RequestInterceptor {
    embedder_proxy: GenericEmbedderProxy<NetToEmbedderMsg>,
}

impl RequestInterceptor {
    pub fn new(embedder_proxy: GenericEmbedderProxy<NetToEmbedderMsg>) -> RequestInterceptor {
        RequestInterceptor { embedder_proxy }
    }

    pub(crate) async fn intercept_request(
        &self,
        request: &mut Request,
        response: &mut Option<Response>,
        timing_info: &ResourceFetchTimingContainer,
    ) {
        let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
        let is_for_main_frame = is_navigation_of_a_tab(request);
        let is_redirect = request.redirect_count > 0;
        let web_resource_request = WebResourceRequest {
            webview_id: request.target_webview_id,
            pipeline_id: request.pipeline_id,
            method: request.method.clone(),
            url: request.url(),
            headers: request.headers.clone(),
            destination: request.destination,
            referrer_url: request.referrer.to_url().cloned(),
            is_for_main_frame,
            is_redirect,
            is_reading_ahead: request.purpose == RequestPurpose::ReadingAhead,
            is_background_refresh: request.purpose == RequestPurpose::BackgroundRefresh,
            is_own_download: request.purpose == RequestPurpose::OwnDownload,
            keeps_connection_open: matches!(request.mode, RequestMode::WebSocket { .. }),
            // `url()` is the first address of the request; a redirect adds the address it
            // points to at the end of the list.
            redirect_url: is_redirect.then(|| request.current_url()),
            // `main_fetch` has set a refused answer (policy, bad port, mixed content, ...)
            // before it asks the embedder.
            is_already_refused: response.is_some(),
            page_url: request
                .client
                .as_ref()
                .and_then(|client| client.top_level_url.clone()),
        };

        self.embedder_proxy
            .send(NetToEmbedderMsg::WebResourceRequested(
                request.target_webview_id,
                web_resource_request,
                sender,
            ));

        // TODO: use done_chan and run in CoreResourceThreadPool.
        let mut accumulated_body = Vec::new();
        while let Some(message) = receiver.recv().await {
            match message {
                WebResourceResponseMsg::Start(webresource_response) => {
                    let timing = timing_info.inner().clone();
                    let mut response_override =
                        Response::new(webresource_response.url.into(), timing);
                    response_override.headers = webresource_response.headers;
                    response_override.status = HttpStatus::new(
                        webresource_response.status_code,
                        webresource_response.status_message,
                    );
                    *response = Some(response_override);
                },
                WebResourceResponseMsg::SendBodyData(data) => {
                    accumulated_body.push(data);
                },
                WebResourceResponseMsg::FinishLoad => {
                    if accumulated_body.is_empty() {
                        break;
                    }
                    let Some(response) = response.as_mut() else {
                        error!("Received unexpected FinishLoad message");
                        break;
                    };
                    *response.body.lock() =
                        ResponseBody::Done(accumulated_body.into_iter().flatten().collect());
                    break;
                },
                WebResourceResponseMsg::CancelLoad => {
                    *response = Some(Response::network_error(NetworkError::LoadCancelled));
                    break;
                },
                WebResourceResponseMsg::DoNotIntercept => break,
            }
        }
    }
}
