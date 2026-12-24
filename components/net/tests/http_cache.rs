/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use http::header::{CACHE_CONTROL, CONTENT_LENGTH, CONTENT_RANGE, EXPIRES, HeaderValue, RANGE};
use http::{HeaderMap, StatusCode};
use net::http_cache::{CacheKey, HttpCache, HttpCacheAssignment, ValidationStatus, refresh};
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder};
use net_traits::response::{Response, ResponseBody};
use net_traits::{ResourceFetchTiming, ResourceTimingType};
use servo_base::id::TEST_PIPELINE_ID;
use servo_config::prefs::Preferences;
use servo_url::ServoUrl;
use tokio::sync::mpsc::unbounded_channel as unbounded;

#[tokio::test]
async fn test_refreshing_resource_sets_done_chan_the_appropriate_value() {
    let response_bodies = vec![
        ResponseBody::Receiving(vec![]),
        ResponseBody::Empty,
        ResponseBody::Done(vec![]),
    ];
    let url = ServoUrl::parse("https://servo.org").unwrap();
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .build();
    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut response = Response::new(url.clone(), timing);
    // Expires header makes the response cacheable.
    response
        .headers
        .insert(EXPIRES, HeaderValue::from_str("-10").unwrap());
    let cache = HttpCache::new(HttpCacheAssignment::Private);
    for body in response_bodies {
        *response.body.lock() = body.clone();
        // First, store the 'normal' response.
        let mut resource = {
            let guard = cache.get_or_guard(CacheKey::new(&request)).await;
            guard.insert(&request, &response);
            cache.get_or_guard(CacheKey::new(&request)).await
        };
        // Second, mutate the response into a 304 response, and refresh the stored one.
        response.status = StatusCode::NOT_MODIFIED.into();
        let (send, recv) = unbounded();
        let mut done_chan = Some((send, recv));
        let refreshed_response = refresh(
            &request,
            response.clone(),
            &mut done_chan,
            resource.try_as_mut().unwrap(),
        );
        // Ensure a resource was found, and refreshed.
        assert!(refreshed_response.is_some());
        match body {
            ResponseBody::Receiving(_) => assert!(done_chan.is_some()),
            ResponseBody::Empty | ResponseBody::Done(_) => assert!(done_chan.is_none()),
        }
    }
}

#[tokio::test]
async fn test_skip_incomplete_cache_for_range_request_with_no_end_bound() {
    let actual_body_len = 10;
    let incomplete_response_body = &[1, 2, 3, 4, 5];
    let url = ServoUrl::parse("https://servo.org").unwrap();

    let cache = HttpCache::new(HttpCacheAssignment::Private);
    let mut headers = HeaderMap::new();

    headers.insert(
        RANGE,
        HeaderValue::from_str(&format!("bytes={}-", 0)).unwrap(),
    );
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .headers(headers)
    .build();

    // Store incomplete response to http_cache
    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut initial_incomplete_response = Response::new(url.clone(), timing);
    *initial_incomplete_response.body.lock() =
        ResponseBody::Done(incomplete_response_body.to_vec());
    initial_incomplete_response.headers.insert(
        CONTENT_RANGE,
        HeaderValue::from_str(&format!(
            "bytes 0-{}/{}",
            actual_body_len - 1,
            actual_body_len
        ))
        .unwrap(),
    );
    initial_incomplete_response.headers.insert(
        CONTENT_LENGTH,
        HeaderValue::from_str(&format!("{}", actual_body_len)).unwrap(),
    );
    initial_incomplete_response
        .headers
        .insert(EXPIRES, HeaderValue::from_str("0").unwrap());
    initial_incomplete_response.status = StatusCode::PARTIAL_CONTENT.into();
    cache.store(&request, &initial_incomplete_response).await;

    // Try to construct response from http_cache
    let mut done_chan = None;
    let consecutive_response = cache.construct_response(&request, &mut done_chan).await;
    assert!(
        consecutive_response.is_none(),
        "Should not construct response from incomplete response!"
    );
}

/// The body of the stored representation of the tests of parts: 100 bytes, each its own offset.
fn whole_body() -> Vec<u8> {
    (0..100).collect()
}

fn range_request(range: Option<&str>) -> net_traits::request::Request {
    let url = ServoUrl::parse("https://servo.org").unwrap();
    let mut headers = HeaderMap::new();
    if let Some(range) = range {
        headers.insert(RANGE, HeaderValue::from_str(range).unwrap());
    }
    RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .headers(headers)
    .build()
}

/// A response that holds `body`, with `content_range` and the body's own length.
fn stored_response(status: StatusCode, content_range: Option<&str>, body: Vec<u8>) -> Response {
    let url = ServoUrl::parse("https://servo.org").unwrap();
    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut response = Response::new(url, timing);
    response.status = status.into();
    response
        .headers
        .insert(CACHE_CONTROL, HeaderValue::from_static("max-age=3600"));
    response
        .headers
        .insert(CONTENT_LENGTH, HeaderValue::from(body.len()));
    if let Some(content_range) = content_range {
        response
            .headers
            .insert(CONTENT_RANGE, HeaderValue::from_str(content_range).unwrap());
    }
    *response.body.lock() = ResponseBody::Done(body);
    response
}

/// `response` is the bytes `first` to `last` of the 100, and says so.
fn assert_part(response: &Response, first: usize, last: usize) {
    assert_eq!(response.status, StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        *response.body.lock(),
        ResponseBody::Done(whole_body()[first..=last].to_vec())
    );
    assert_eq!(
        response.headers.get(CONTENT_RANGE).unwrap(),
        &format!("bytes {first}-{last}/100")
    );
    assert_eq!(
        response.headers.get(CONTENT_LENGTH).unwrap(),
        &(last - first + 1).to_string()
    );
}

async fn part_from_cache(cache: &HttpCache, range: &str) -> Response {
    cache
        .construct_response(&range_request(Some(range)), &mut None)
        .await
        .expect("the cache has the part")
}

#[tokio::test]
async fn a_part_of_a_stored_206_names_its_own_range() {
    let cache = HttpCache::new(HttpCacheAssignment::Private);
    // What a media element's first request, `bytes=0-`, is answered with.
    let stored = stored_response(
        StatusCode::PARTIAL_CONTENT,
        Some("bytes 0-99/100"),
        whole_body(),
    );
    cache.store(&range_request(Some("bytes=0-")), &stored).await;

    assert_part(&part_from_cache(&cache, "bytes=50-").await, 50, 99);
    assert_part(&part_from_cache(&cache, "bytes=10-19").await, 10, 19);
    // The stored range is what it was: the whole is still there to be had.
    assert_part(&part_from_cache(&cache, "bytes=0-99").await, 0, 99);
}

#[tokio::test]
async fn a_part_of_a_stored_206_that_begins_in_the_middle() {
    let cache = HttpCache::new(HttpCacheAssignment::Private);
    let stored = stored_response(
        StatusCode::PARTIAL_CONTENT,
        Some("bytes 20-99/100"),
        whole_body()[20..].to_vec(),
    );
    cache
        .store(&range_request(Some("bytes=20-")), &stored)
        .await;

    assert_part(&part_from_cache(&cache, "bytes=50-").await, 50, 99);
    assert_part(&part_from_cache(&cache, "bytes=30-39").await, 30, 39);
    assert_part(&part_from_cache(&cache, "bytes=20-").await, 20, 99);
}

#[tokio::test]
async fn a_part_of_a_stored_200_names_its_own_range() {
    let cache = HttpCache::new(HttpCacheAssignment::Private);
    let stored = stored_response(StatusCode::OK, None, whole_body());
    cache.store(&range_request(None), &stored).await;

    assert_part(&part_from_cache(&cache, "bytes=0-").await, 0, 99);
    assert_part(&part_from_cache(&cache, "bytes=50-").await, 50, 99);
    assert_part(&part_from_cache(&cache, "bytes=10-19").await, 10, 19);

    let whole = cache
        .construct_response(&range_request(None), &mut None)
        .await
        .expect("the cache has the whole");
    assert!(whole.headers.get(CONTENT_RANGE).is_none());
    assert_eq!(whole.headers.get(CONTENT_LENGTH).unwrap(), "100");

    // No bytes, no range to name: the server is asked.
    assert!(
        cache
            .construct_response(&range_request(Some("bytes=100-")), &mut None)
            .await
            .is_none()
    );
}

#[tokio::test]
async fn a_part_from_the_middle_of_a_stored_answer_says_where_it_begins() {
    let body: Vec<u8> = (0..9000u32).map(|offset| offset as u8).collect();
    for (status, content_range) in [
        (StatusCode::OK, None),
        (StatusCode::PARTIAL_CONTENT, Some("bytes 0-8999/9000")),
    ] {
        let cache = HttpCache::new(HttpCacheAssignment::Private);
        let stored = stored_response(status, content_range, body.clone());
        cache.store(&range_request(Some("bytes=0-")), &stored).await;

        let part = part_from_cache(&cache, "bytes=5000-").await;
        assert_eq!(part.status, StatusCode::PARTIAL_CONTENT);
        assert_eq!(
            part.headers.get(CONTENT_RANGE).unwrap(),
            "bytes 5000-8999/9000"
        );
        assert_eq!(*part.body.lock(), ResponseBody::Done(body[5000..].to_vec()));
    }
}

#[tokio::test]
async fn a_part_keeps_its_range_after_a_304() {
    for (status, content_range) in [
        (StatusCode::OK, None),
        (StatusCode::PARTIAL_CONTENT, Some("bytes 0-99/100")),
    ] {
        let cache = HttpCache::new(HttpCacheAssignment::Private);
        let request = range_request(Some("bytes=50-"));
        let stored = stored_response(status, content_range, whole_body());
        cache.store(&request, &stored).await;

        let mut not_modified = stored_response(StatusCode::NOT_MODIFIED, None, vec![]);
        not_modified.headers.remove(CONTENT_LENGTH);
        let mut resources = cache.get_or_guard(CacheKey::new(&request)).await;
        let refreshed = refresh(
            &request,
            not_modified,
            &mut None,
            resources.try_as_mut().unwrap(),
        )
        .expect("the stored response is refreshed");
        drop(resources);

        assert_part(&refreshed, 50, 99);
        assert_part(&part_from_cache(&cache, "bytes=10-19").await, 10, 19);
    }
}

fn build_stale_while_revalidate_test_request() -> net_traits::request::Request {
    let url = ServoUrl::parse("https://servo.org").unwrap();
    RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .build()
}

/// Store a response with the given `Cache-Control` value, then return the
/// freshness state [`ValidationStatus`] reported by the cache for a subsequent request.
async fn stale_while_revalidate_freshness_for_cache_control(
    cache_control: &str,
) -> ValidationStatus {
    let url = ServoUrl::parse("https://servo.org").unwrap();
    let request = build_stale_while_revalidate_test_request();

    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut response = Response::new(url, timing);
    *response.body.lock() = ResponseBody::Done(vec![1, 2, 3]);
    response
        .headers
        .insert(CACHE_CONTROL, HeaderValue::from_str(cache_control).unwrap());

    let cache = HttpCache::new(HttpCacheAssignment::Private);
    cache.store(&request, &response).await;

    let mut done_chan = None;
    cache
        .construct_response_freshness(&request, &mut done_chan)
        .await
        .expect("a response should be constructable from the cache")
}

#[tokio::test]
async fn test_stale_within_stale_while_revalidate_window_serves_immediately_and_revalidates_in_background()
 {
    let validation_status =
        stale_while_revalidate_freshness_for_cache_control("max-age=0, stale-while-revalidate=30")
            .await;
    assert_eq!(
        validation_status,
        ValidationStatus::Stale {
            revalidate_in_background: true
        },
        "stale response within the stale-while-revalidate window should be served immediately \
         and revalidated in the background"
    );
}

#[tokio::test]
async fn test_stale_without_stale_while_revalidate_requires_synchronous_validation() {
    let validation_status = stale_while_revalidate_freshness_for_cache_control("max-age=0").await;
    assert_eq!(
        validation_status,
        ValidationStatus::Stale {
            revalidate_in_background: false
        },
        "stale response without stale-while-revalidate must be synchronously revalidated"
    );
}

#[tokio::test]
async fn test_stale_while_revalidate_not_used_when_request_demands_revalidation() {
    let url = ServoUrl::parse("https://servo.org").unwrap();

    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut response = Response::new(url.clone(), timing);
    *response.body.lock() = ResponseBody::Done(vec![1, 2, 3]);
    response.headers.insert(
        CACHE_CONTROL,
        HeaderValue::from_str("max-age=0, stale-while-revalidate=30").unwrap(),
    );

    let store_request = build_stale_while_revalidate_test_request();
    let cache = HttpCache::new(HttpCacheAssignment::Private);
    cache.store(&store_request, &response).await;

    let mut req_headers = HeaderMap::new();
    req_headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .headers(req_headers)
    .build();

    let mut done_chan = None;
    let validation_status = cache
        .construct_response_freshness(&request, &mut done_chan)
        .await
        .expect("a response should be constructable from the cache");
    assert_eq!(
        validation_status,
        ValidationStatus::Stale {
            revalidate_in_background: false
        },
        "a no-cache request must trigger synchronous validation, not background revalidation"
    );
}

#[tokio::test]
async fn http_cache_get_items() {
    servo_config::prefs::set(Preferences {
        network_http_cache_size: 4,
        ..Default::default()
    });
    let cache = HttpCache::new(HttpCacheAssignment::Private);
    let url = ServoUrl::parse(&format!("https://www.servo.org/really_long_request")).unwrap();
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::new(url.clone(), None),
        Referrer::NoReferrer,
    )
    .pipeline_id(Some(TEST_PIPELINE_ID))
    .origin(url.origin())
    .build();
    let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
    let mut response = Response::new(url, timing);
    response
        .headers
        .insert(CACHE_CONTROL, HeaderValue::from_static("max-age=36000"));
    *response.body.lock() = ResponseBody::Done(vec![1, 2, 3]);
    cache.store(&request, &response).await;

    let cache_result = cache.construct_response(&request, &mut None).await;

    assert!(cache_result.is_some());
    let cache_result = cache_result.unwrap();
    assert_eq!(
        &*cache_result.body.lock(),
        &ResponseBody::Done(vec![1, 2, 3])
    );
}

#[tokio::test]
async fn http_cache_size() {
    servo_config::prefs::set(Preferences {
        network_http_cache_size: 4,
        ..Default::default()
    });
    let cache = HttpCache::new(HttpCacheAssignment::Private);

    // Fill requests that are not done
    for i in 0..4 {
        let url = ServoUrl::parse(&format!("https://www.servo.org/{i}")).unwrap();
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::new(url.clone(), None),
            Referrer::NoReferrer,
        )
        .pipeline_id(Some(TEST_PIPELINE_ID))
        .origin(url.origin())
        .build();
        let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
        let mut response = Response::new(url, timing);
        response
            .headers
            .insert(CACHE_CONTROL, HeaderValue::from_static("max-age=36000"));
        *response.body.lock() = ResponseBody::Done(vec![1, 2, 3]);

        cache.store(&request, &response).await;
    }

    assert_eq!(cache.len(), 4);
}

#[tokio::test]
async fn http_cache_do_not_evict_unfinished_requests() {
    servo_config::prefs::set(Preferences {
        network_http_cache_size: 4,
        ..Default::default()
    });
    let cache = HttpCache::new(HttpCacheAssignment::Private);

    // Store a not yet finished request
    let not_finished_request = {
        let url = ServoUrl::parse(&format!("https://www.servo.org/really_long_request")).unwrap();
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::new(url.clone(), None),
            Referrer::NoReferrer,
        )
        .pipeline_id(Some(TEST_PIPELINE_ID))
        .origin(url.origin())
        .build();
        let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
        let mut response = Response::new(url, timing);
        response
            .headers
            .insert(CACHE_CONTROL, HeaderValue::from_static("max-age=36000"));
        *response.body.lock() = ResponseBody::Receiving(vec![1, 2, 3]);
        cache.store(&request, &response).await;
        request
    };

    // Fill requests that are not done
    for i in 0..12 {
        let url = ServoUrl::parse(&format!("https://www.servo.org/{i}")).unwrap();
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::new(url.clone(), None),
            Referrer::NoReferrer,
        )
        .pipeline_id(Some(TEST_PIPELINE_ID))
        .origin(url.origin())
        .build();
        let timing = ResourceFetchTiming::new(ResourceTimingType::Navigation);
        let mut response = Response::new(url, timing);
        response
            .headers
            .insert(CACHE_CONTROL, HeaderValue::from_static("max-age=36000"));
        *response.body.lock() = ResponseBody::Done(vec![1, 2, 3]);

        cache.store(&request, &response).await;
    }

    let result = cache
        .construct_response(&not_finished_request, &mut None)
        .await;
    println!("cache {:?}", cache);
    assert!(result.is_some());
}
