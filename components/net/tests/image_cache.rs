/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use embedder_traits::resources::ResourceBytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use malloc_size_of_derive::MallocSizeOf;
use net::image_cache::ImageCacheFactoryImpl;
use net_traits::image_cache::{
    FontResolver, ImageCache, ImageCacheFactory, ImageCacheResponseMessage, ImageCacheResult,
    ImageLoadListener, ImageOrMetadataAvailable, ImageResponse, PendingImageId,
    PendingImageResponse, RasterizationResult, VectorImage,
};
use net_traits::request::RequestId;
use net_traits::{
    FetchMetadata, FetchResponseMsg, FilteredMetadata, Metadata, NetworkError, ResourceFetchTiming,
    ResourceTimingType,
};
use paint_api::{CrossProcessPaintApi, PaintMessage};
use pixels::DefaultImageCodec;
// For dummy Font Resolver
use resvg::usvg::{Font, fontdb};
use servo_base::id::{PipelineId, TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use servo_url::ServoUrl;
use uuid::Uuid;
use webrender_api::ImageKey;

use crate::mock_origin;

#[derive(MallocSizeOf)]
struct DummyFontResolver;

impl FontResolver for DummyFontResolver {
    fn resolve(&self, _: &Font, _: &mut Arc<fontdb::Database>) -> Option<fontdb::ID> {
        None
    }

    fn resolve_fallback(
        &self,
        _: char,
        _: &[fontdb::ID],
        _: &mut Arc<fontdb::Database>,
    ) -> Option<fontdb::ID> {
        None
    }
}

fn create_test_image_cache() -> (Arc<dyn ImageCache>, Receiver<PipelineId>) {
    let (sender, receiver) = unbounded();
    let paint_api = CrossProcessPaintApi::dummy_with_callback(Some(Box::new(move |msg| {
        if let PaintMessage::GenerateImageKeysForPipeline(_, pipeline_id) = msg {
            let _ = sender.send(pipeline_id);
        }
    })));
    let dummy_resolver = Arc::new(DummyFontResolver);
    let image_decoder = Arc::new(DefaultImageCodec::default());

    let factory = ImageCacheFactoryImpl::new(image_decoder, ResourceBytes::from_vec(vec![]));
    let cache = factory.create(
        TEST_WEBVIEW_ID,
        TEST_PIPELINE_ID,
        &paint_api,
        dummy_resolver.clone(),
    );
    (cache, receiver)
}

fn handle_pending_key_requests(cache: &Arc<dyn ImageCache>, receiver: &Receiver<PipelineId>) {
    while let Ok(_pipeline_id) = receiver.try_recv() {
        let keys: Vec<_> = (0..10)
            .map(|i| ImageKey::new(webrender_api::IdNamespace(42), i as u32))
            .collect();
        cache.dispatch_fill_key_cache_with_batch_of_keys(keys);
    }
}

fn create_test_listener(id: PendingImageId, sender: Sender<ImageResponse>) -> ImageLoadListener {
    let callback = Box::new(move |msg: ImageCacheResponseMessage| {
        if let ImageCacheResponseMessage::NotifyPendingImageLoadStatus(PendingImageResponse {
            response,
            ..
        }) = msg
        {
            let _ = sender.send(response);
        }
    });
    ImageLoadListener::new(callback, TEST_PIPELINE_ID, id)
}

fn jpeg_image_bytes() -> Vec<u8> {
    include_bytes!("test.jpeg").to_vec()
}

fn svg_image_bytes() -> Vec<u8> {
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
    <circle cx="50" cy="50" r="40" fill="red"/>
</svg>"#
        .to_vec()
}

fn create_test_metadata(mime_type: Option<mime::Mime>) -> FetchMetadata {
    let url = ServoUrl::parse("http://example.com").unwrap();
    let mut metadata = Metadata::default(url);
    metadata.set_content_type(mime_type.as_ref());
    FetchMetadata::Filtered {
        filtered: FilteredMetadata::Opaque,
        unsafe_: metadata,
    }
}

fn create_request_id() -> RequestId {
    RequestId(Uuid::nil())
}

fn create_timing() -> ResourceFetchTiming {
    ResourceFetchTiming::new(ResourceTimingType::Resource)
}

#[test]
fn test_get_cached_image_status_before_request() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::ReadyForRequest(id) => {
            assert!(id.0 > 0);
        },
        _ => panic!("Expected ReadyForRequest"),
    }
}

#[test]
fn test_get_cached_image_status_no_response_data() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Pending(pending_id) => {
            assert_eq!(id, pending_id);
        },
        _ => panic!("Expected Pending after initial request"),
    }
}

#[test]
fn test_notify_pending_response_with_headers() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Pending(pending_id) => {
            assert_eq!(id, pending_id);
        },
        _ => panic!("Expected Pending after headers received"),
    }
}

#[test]
fn test_notify_pending_response_with_partial_chunk() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let small_chunk = vec![0u8; 10];
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), small_chunk.into()),
    );

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Pending(pending_id) => {
            assert_eq!(id, pending_id);
        },
        _ => panic!("Expected Pending with insufficient data"),
    }
}

#[test]
fn test_notify_pending_response_with_metadata_chunk() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    let metadata_chunk = jpeg_bytes[..200.min(jpeg_bytes.len())].to_vec();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), metadata_chunk.into()),
    );

    let result = cache.get_cached_image_status(url, &origin, None);

    match result {
        ImageCacheResult::Available(ImageOrMetadataAvailable::MetadataAvailable(metadata, _)) => {
            assert!(metadata.width > 0);
            assert!(metadata.height > 0);
        },
        ImageCacheResult::Pending(_) => {},
        _ => panic!("Expected MetadataAvailable or Pending"),
    }
}

#[test]
fn test_notify_pending_response_complete() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        if matches!(
            result,
            ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { .. })
        ) {
            break;
        }
    }

    let image = cache.get_image(url, origin, None);
    assert!(image.is_some());
    assert!(image.unwrap().as_raster_image().is_some());
}

#[test]
fn test_notify_pending_response_network_error() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Err(NetworkError::InvalidMethod)),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(
            create_request_id(),
            Err(NetworkError::InvalidMethod),
            create_timing(),
        ),
    );

    let result = cache.get_cached_image_status(url, &origin, None);
    assert!(matches!(result, ImageCacheResult::FailedToLoadOrDecode));
}

#[test]
fn test_image_listener_on_complete_response() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender, receiver) = unbounded();
    let listener = create_test_listener(id, sender);

    cache.add_listener(listener);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        match receiver.recv_timeout(Duration::from_millis(10)) {
            Ok(response) => match response {
                ImageResponse::Loaded(..) | ImageResponse::MetadataLoaded(..) => break,
                _ => {},
            },
            Err(_) => {},
        }
    }
}

#[test]
fn test_image_listener_on_network_error() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender, receiver) = unbounded();
    let listener = create_test_listener(id, sender);

    cache.add_listener(listener);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Err(NetworkError::InvalidMethod)),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(
            create_request_id(),
            Err(NetworkError::InvalidMethod),
            create_timing(),
        ),
    );

    match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
        Ok(ImageResponse::FailedToLoadOrDecode) => {},
        Ok(_) => panic!("Expected FailedToLoadOrDecode response"),
        Err(_) => panic!("Expected to receive error response"),
    }
}

#[test]
fn test_image_listener_on_metadata_available() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender, receiver) = unbounded();
    let listener = create_test_listener(id, sender);

    cache.add_listener(listener);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    let metadata_chunk = jpeg_bytes[..200.min(jpeg_bytes.len())].to_vec();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), metadata_chunk.into()),
    );

    match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
        Ok(ImageResponse::MetadataLoaded(metadata)) => {
            assert!(metadata.width > 0);
            assert!(metadata.height > 0);
        },
        Ok(_) => {},
        Err(_) => {},
    }
}

#[test]
fn test_get_image_returns_none_when_not_loaded() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.png").unwrap();
    let origin = mock_origin();

    let image = cache.get_image(url, origin, None);
    assert!(image.is_none());
}

#[test]
fn test_multiple_listeners_same_image() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    let (sender1, receiver1) = unbounded();
    let listener1 = create_test_listener(id, sender1);

    let (sender2, receiver2) = unbounded();
    let listener2 = create_test_listener(id, sender2);

    cache.add_listener(listener1);
    cache.add_listener(listener2);

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        match receiver1.recv_timeout(Duration::from_millis(10)) {
            Ok(ImageResponse::Loaded(..) | ImageResponse::MetadataLoaded(..)) => break,
            Ok(_) => {},
            Err(_) => {},
        }
    }

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        match receiver2.recv_timeout(Duration::from_millis(10)) {
            Ok(ImageResponse::Loaded(..) | ImageResponse::MetadataLoaded(..)) => break,
            Ok(_) => {},
            Err(_) => {},
        }
    }
}

#[test]
fn test_cached_image_reuse() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/test.jpeg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(create_request_id(), Ok(create_test_metadata(None))),
    );

    let jpeg_bytes = jpeg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), jpeg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        if matches!(result, ImageCacheResult::Available(_)) {
            break;
        }
    }
}

/// Load the given SVG document and wait until it is in the cache.
fn load_svg_image(svg_bytes: Vec<u8>) -> (Arc<dyn ImageCache>, VectorImage) {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };
    (cache, vec_img)
}

#[test]
fn test_svg_rasterization() {
    let (cache, vec_img) = load_svg_image(svg_image_bytes());
    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    cache.rasterize_vector_image(vec_img.id, size, None);
}

#[test]
fn test_natural_size_of_svg() {
    let natural_size = |attributes: &str| {
        let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {attributes}></svg>"#);
        let (_, image) = load_svg_image(svg.into_bytes());
        let size = image.natural_size;
        (size.width, size.height, size.ratio)
    };

    assert_eq!(
        natural_size(r#"width="30" height="20px" viewBox="0 0 10 10""#),
        (Some(30.), Some(20.), Some(1.5))
    );
    assert_eq!(
        natural_size(r#"viewBox="0 0 10 20""#),
        (None, None, Some(0.5))
    );
    assert_eq!(
        natural_size(r#"width="100%" height="100%" viewBox="1,2,40,20""#),
        (None, None, Some(2.))
    );
    assert_eq!(
        natural_size(r#"width="30" viewBox="0 0 10 20""#),
        (Some(30.), None, Some(0.5))
    );
    assert_eq!(natural_size(r#"height="30""#), (None, Some(30.), None));
    assert_eq!(natural_size(""), (None, None, None));
}

#[test]
fn test_natural_size_of_compressed_svg() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 20"></svg>"#)
        .unwrap();
    let (_, image) = load_svg_image(encoder.finish().unwrap());
    let size = image.natural_size;
    assert_eq!(
        (size.width, size.height, size.ratio),
        (None, None, Some(0.5))
    );
}

fn gzip(source: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(source).unwrap();
    encoder.finish().unwrap()
}

/// Whether the SVG is shown. If not, it is broken like a picture that cannot be read.
fn is_svg_shown(source: &[u8]) -> bool {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();
    let ImageCacheResult::ReadyForRequest(id) =
        cache.get_cached_image_status(url.clone(), &origin, None)
    else {
        panic!("Expected ReadyForRequest");
    };
    for message in [
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), source.to_vec().into()),
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    ] {
        cache.notify_pending_response(id, message);
    }
    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        match cache.get_cached_image_status(url.clone(), &origin, None) {
            ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { .. }) => {
                return true;
            },
            ImageCacheResult::FailedToLoadOrDecode => return false,
            _ => std::thread::sleep(Duration::from_millis(10)),
        }
    }
}

/// An SVG with an entity of `length` bytes that is used `uses` times.
fn svg_with_entity(length: usize, uses: usize) -> Vec<u8> {
    let entity = "x".repeat(length);
    let content = r#"<g class="&a;"/>"#.repeat(uses);
    format!(
        r#"<!DOCTYPE svg [<!ENTITY a "{entity}">]>
        <svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{content}</svg>"#
    )
    .into_bytes()
}

/// An SVG that shows a picture in a `data:` address `uses` times.
fn svg_with_picture(mime: &str, picture: &[u8], uses: usize) -> Vec<u8> {
    let picture: String = picture.iter().map(|byte| format!("%{byte:02x}")).collect();
    let content = r##"<use xlink:href="#a"/>"##.repeat(uses);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
        width="10" height="10">
        <defs><image id="a" xlink:href="data:{mime},{picture}"/></defs>{content}</svg>"#
    )
    .into_bytes()
}

#[test]
fn test_svg_with_too_large_entities_is_broken() {
    assert!(is_svg_shown(&svg_with_entity(80, 50)));
    // 60 kB that become 30 MB: more than entities may add, and less than a picture may have.
    assert!(!is_svg_shown(&svg_with_entity(10_000, 3_000)));
}

#[test]
fn test_compressed_svg_with_too_large_entities_is_broken() {
    assert!(is_svg_shown(&gzip(&svg_with_entity(80, 50))));
    assert!(!is_svg_shown(&gzip(&svg_with_entity(10_000, 3_000))));
}

#[test]
fn test_svg_that_is_compressed_twice_is_broken() {
    let picture = gzip(&gzip(&svg_with_entity(80, 50)));
    assert!(!is_svg_shown(&picture));
    let svg = svg_with_picture("image/svg+xml", &picture, 1);
    assert!(!is_svg_shown(&svg));
}

#[test]
fn test_svg_that_is_too_large_when_unpacked_is_broken() {
    let svg = |spaces: usize| {
        let content = " ".repeat(spaces);
        gzip(
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{content}</svg>"#
            )
            .as_bytes(),
        )
    };
    assert!(is_svg_shown(&svg(1024 * 1024)));
    assert!(!is_svg_shown(&svg(32 * 1024 * 1024)));
}

#[test]
fn test_svg_inside_of_svg_has_the_same_limits() {
    let small = svg_with_entity(80, 50);
    let large = svg_with_entity(10_000, 3_000);
    for mime in ["image/svg+xml", "text/plain"] {
        for (small, large) in [(small.clone(), large.clone()), (gzip(&small), gzip(&large))] {
            assert!(is_svg_shown(&svg_with_picture(mime, &small, 1)));
            assert!(!is_svg_shown(&svg_with_picture(mime, &large, 1)));
        }
    }
}

#[test]
fn test_svgs_inside_of_svg_have_one_limit_together() {
    // The entities add 10 MB, which is allowed for each.
    let picture = svg_with_entity(10_000, 1_000);
    let svg = |uses| svg_with_picture("image/svg+xml", &picture, uses);
    assert!(is_svg_shown(&svg(2)));
    assert!(!is_svg_shown(&svg(10)));
}

#[test]
fn test_svg_of_drawing_programs_is_shown() {
    // Adobe Illustrator 16, with a document type and eight entities.
    let illustrator =
        include_bytes!("../../../tests/wpt/tests/css/css-images/support/1x1-green.svg");
    assert!(illustrator.windows(8).any(|bytes| bytes == b"<!ENTITY"));
    assert!(is_svg_shown(illustrator));
    // Inkscape 0.43.
    assert!(is_svg_shown(include_bytes!(
        "../../../tests/blink_perf_tests/perf_tests/svg/resources/Samurai.svg"
    )));
    // CorelDRAW, with a document type.
    assert!(is_svg_shown(include_bytes!(
        "../../../tests/blink_perf_tests/perf_tests/svg/resources/HarveyRayner.svg"
    )));
}

#[test]
fn test_rasterization_listener() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    let notified = Arc::new(AtomicBool::new(false));
    let notified_clone = notified.clone();

    let callback = Box::new(move |msg: ImageCacheResponseMessage| {
        if let ImageCacheResponseMessage::VectorImageRasterizationComplete(_) = msg {
            notified_clone.store(true, Ordering::SeqCst);
        }
    });

    cache.rasterize_vector_image(vec_img.id, size, None);

    cache.add_rasterization_complete_listener(TEST_PIPELINE_ID, vec_img.id, size, callback);

    loop {
        handle_pending_key_requests(&cache, &key_receiver);
        if notified.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
/// Test if multiple rasterization requests rasterize the svg only once.
fn test_svg_rasterization_do_not_double_rasterize() {
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    // Because we do not set image keys yet, the rasterization task will never finish, so we know the added tasks will stay in the queue.
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    assert_eq!(cache.number_of_rasterize_tasks(), 1);
}

/// Draw an SVG of 40 by 10 pixels, and return the colors in the middle of its four squares.
fn colors_of_squares(content: &str) -> [[u8; 4]; 4] {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let source = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' \
         width='40' height='10'>{content}</svg>"
    );
    let image_id = load_svg_source(&cache, &key_receiver, &url, source.into_bytes());
    let size = webrender_api::units::DeviceIntSize::new(40, 10);
    let image = loop {
        if let RasterizationResult::Image(image) =
            cache.rasterize_vector_image(image_id, size, None)
        {
            break image;
        }
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(Duration::from_millis(10));
    };
    [5, 15, 25, 35].map(|x| {
        let start = (5 * 40 + x) * 4;
        image.bytes[start..start + 4].try_into().unwrap()
    })
}

const NOTHING: [u8; 4] = [0, 0, 0, 0];
const RED: [u8; 4] = [255, 0, 0, 255];
const LIME: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// `first`, `second` and `third` each show a square and use the next one.
const CIRCLE_OF_THREE: &str = "<defs>\
    <g id='first'><path fill='red' d='M0 0h10v10h-10z'/><use href='#second'/></g>\
    <g id='second'><path fill='lime' d='M10 0h10v10h-10z'/><use xlink:href='#third'/></g>\
    <g id='third'><path fill='blue' d='M20 0h10v10h-10z'/><use href=' #first '/></g>\
    </defs>";

#[test]
fn test_svg_circle_of_uses_loses_only_the_last_use() {
    // Wherever the circle is entered, each of the three is there once.
    for entry in ["first", "second", "third"] {
        let content = format!(
            "{CIRCLE_OF_THREE}<path fill='red' d='M30 0h10v10h-10z'/><use href='#{entry}'/>"
        );
        assert_eq!(
            colors_of_squares(&content),
            [RED, LIME, BLUE, RED],
            "{entry}"
        );
    }
}

#[test]
fn test_svg_circle_of_uses_is_entered_in_two_places() {
    // The second one is drawn over the first, and needs all three of them too.
    let content = format!(
        "{CIRCLE_OF_THREE}<use href='#second'/><path fill='red' d='M0 0h40v10h-40z'/>\
         <use href='#third'/>"
    );
    assert_eq!(colors_of_squares(&content), [RED, LIME, BLUE, RED]);
}

#[test]
fn test_svg_element_that_uses_itself_is_drawn() {
    let content = "<defs><g id='itself'><path fill='red' d='M0 0h10v10h-10z'/>\
                   <use href='#itself' x='10'/></g></defs><use href='#itself' x='20'/>";
    assert_eq!(colors_of_squares(content), [NOTHING, NOTHING, RED, NOTHING]);
}

#[test]
fn test_svg_use_of_an_element_around_the_way_to_it_closes_a_circle() {
    // The way goes over `inner`, so `outer`, which has `inner` in it, cannot be used again.
    // That is so too if `inner` is itself used in the circle.
    for use_of_inner in ["", "<use href='#inner'/>"] {
        let content = format!(
            "<defs><g id='outer'><path fill='red' d='M0 0h10v10h-10z'/>\
             <g id='inner'><path fill='lime' d='M10 0h10v10h-10z'/>\
             <use href='#back'/></g></g>\
             <g id='back'><path fill='blue' d='M20 0h10v10h-10z'/>\
             <use href='#outer'/>{use_of_inner}</g></defs><use href='#inner'/>"
        );
        assert_eq!(
            colors_of_squares(&content),
            [NOTHING, LIME, BLUE, NOTHING],
            "{use_of_inner}"
        );
    }
}

#[test]
fn test_svg_circle_of_uses_keeps_the_rest_of_the_document() {
    // What a new source has to keep: styles, gradients, entities and characters with a meaning.
    // The id of the first copy is taken.
    let content = "<style>g > .lime { fill: lime }</style><defs>\
                   <linearGradient id='circle-0'><stop stop-color='blue'/></linearGradient>\
                   <g id='one'><path class='lime' d='M0 0h10v10h-10z'/><use href='#two'/></g>\
                   <g id='two'><path fill='url(#circle-0)' d='M10 0h10v10h-10z'/>\
                   <text>&lt;&amp;&quot;</text><use href='#one'/></g></defs>\
                   <use href='#one'/><use href='#two' x='20'/>";
    assert_eq!(colors_of_squares(content), [LIME, BLUE, LIME, BLUE]);
}

#[test]
fn test_svg_with_very_many_ways_through_its_circles_comes_to_an_end() {
    // Each of 40 elements uses all of them. There are more ways through these than atoms.
    let uses: String = (0..40).map(|i| format!("<use href='#g{i}'/>")).collect();
    let elements: String = (0..40)
        .map(|i| format!("<g id='g{i}'>{uses}</g>"))
        .collect();
    let source = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='10'>\
         <defs>{elements}</defs><use href='#g0'/></svg>"
    );
    let (cache, _key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    request_svg(&cache, &url, source.into_bytes());
    loop {
        // This drawing is too large in any case. The browser goes on.
        match cache.get_cached_image_status(url.clone(), &mock_origin(), None) {
            ImageCacheResult::Pending(_) => std::thread::sleep(Duration::from_millis(10)),
            ImageCacheResult::FailedToLoadOrDecode => break,
            _ => panic!("Expected a drawing that is too large"),
        }
    }
}

/// An SVG with this content and a circle that only `svg_circles.rs` can take out: without its new
/// source, the drawing is not shown.
fn svg_with_circle(content: &str) -> Vec<u8> {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' \
         width='40' height='10'>{CIRCLE_OF_THREE}<use href='#first'/>{content}</svg>"
    )
    .into_bytes()
}

#[test]
fn test_svg_circle_does_not_multiply_a_long_namespace() {
    // Without the prefix, each of the elements has the whole address.
    let svg = |address: usize, elements: usize| {
        svg_with_circle(&format!(
            "<g xmlns:p='{}'>{}</g>",
            "u".repeat(address),
            "<p:a/>".repeat(elements)
        ))
    };
    assert!(is_svg_shown(&svg(100, 100)));
    // 63 kB that would become 30 MB.
    assert!(!is_svg_shown(&svg(3_000, 10_000)));
}

#[test]
fn test_svg_circle_does_not_multiply_escaped_characters() {
    let svg = |marks: usize| svg_with_circle(&format!("<desc>{}</desc>", "\"".repeat(marks)));
    assert!(is_svg_shown(&svg(1_000)));
    // 3 MB that would become 18 MB.
    assert!(!is_svg_shown(&svg(3_000_000)));
}

#[test]
fn test_svg_with_too_many_uses_deep_inside_of_a_circle_is_broken() {
    // All 450 elements around a `<use>` are used, and are kept for it.
    let svg = |uses: usize| {
        let elements: String = (0..450).map(|i| format!("<g id='g{i}'>")).collect();
        let uses_of_all: String = (0..450).map(|i| format!("<use href='#g{i}'/>")).collect();
        svg_with_circle(&format!(
            "{elements}{uses_of_all}{}{}",
            "<use href='#g0'/>".repeat(uses),
            "</g>".repeat(450)
        ))
    };
    assert!(is_svg_shown(&svg(500)));
    assert!(!is_svg_shown(&svg(2_500)));
}

/// Load an SVG at `url`, and wait until it is there.
fn load_svg(
    cache: &Arc<dyn ImageCache>,
    key_receiver: &Receiver<PipelineId>,
    url: &ServoUrl,
) -> PendingImageId {
    load_svg_source(cache, key_receiver, url, svg_image_bytes())
}

/// Load an SVG with this source at `url`, and wait until it is there.
fn load_svg_source(
    cache: &Arc<dyn ImageCache>,
    key_receiver: &Receiver<PipelineId>,
    url: &ServoUrl,
    source: Vec<u8>,
) -> PendingImageId {
    let id = request_svg(cache, url, source);
    loop {
        handle_pending_key_requests(cache, key_receiver);
        if cache.get_image(url.clone(), mock_origin(), None).is_some() {
            return id;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Give the cache an SVG with this source at `url`.
fn request_svg(cache: &Arc<dyn ImageCache>, url: &ServoUrl, source: Vec<u8>) -> PendingImageId {
    let ImageCacheResult::ReadyForRequest(id) =
        cache.get_cached_image_status(url.clone(), &mock_origin(), None)
    else {
        panic!("Expected ReadyForRequest");
    };
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), source.into()),
    );
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );
    id
}

/// Rasterize an SVG for the inline SVG with the given id, and wait until that is done.
fn rasterize_svg(
    cache: &Arc<dyn ImageCache>,
    key_receiver: &Receiver<PipelineId>,
    image_id: PendingImageId,
    svg_id: Uuid,
) {
    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    while !matches!(
        cache.rasterize_vector_image(image_id, size, Some(svg_id)),
        RasterizationResult::Image(_)
    ) {
        handle_pending_key_requests(cache, key_receiver);
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn test_inline_svg_picture_stays_while_another_svg_shows_it() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();
    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    let (first, second) = (Uuid::from_u128(1), Uuid::from_u128(2));

    let image_id = load_svg(&cache, &key_receiver, &url);
    rasterize_svg(&cache, &key_receiver, image_id, first);
    // The picture is ready by now, so the second one starts no work of its own.
    rasterize_svg(&cache, &key_receiver, image_id, second);

    assert!(!cache.evict_inline_svg_picture(&url, &origin, &first));
    assert!(cache.get_image(url.clone(), origin.clone(), None).is_some());
    assert!(matches!(
        cache.rasterize_vector_image(image_id, size, Some(second)),
        RasterizationResult::Image(_)
    ));

    assert!(cache.evict_inline_svg_picture(&url, &origin, &second));
    assert!(cache.get_image(url.clone(), origin.clone(), None).is_none());
    assert!(matches!(
        cache.rasterize_vector_image(image_id, size, None),
        RasterizationResult::InvalidSvgParameters
    ));
}

#[test]
fn test_inline_svg_keeps_its_picture_while_it_gets_a_new_one() {
    let (cache, key_receiver) = create_test_image_cache();
    let old_url = ServoUrl::parse("http://example.com/old.svg").unwrap();
    let new_url = ServoUrl::parse("http://example.com/new.svg").unwrap();
    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    let svg_id = Uuid::from_u128(1);

    let old_id = load_svg(&cache, &key_receiver, &old_url);
    rasterize_svg(&cache, &key_receiver, old_id, svg_id);
    let new_id = load_svg(&cache, &key_receiver, &new_url);
    rasterize_svg(&cache, &key_receiver, new_id, svg_id);

    assert!(matches!(
        cache.rasterize_vector_image(old_id, size, Some(svg_id)),
        RasterizationResult::Image(_)
    ));
    assert!(cache.evict_inline_svg_picture(&old_url, &mock_origin(), &svg_id));
    assert!(matches!(
        cache.rasterize_vector_image(new_id, size, Some(svg_id)),
        RasterizationResult::Image(_)
    ));
}

#[test]
fn test_evicted_inline_svg_picture_ends_the_wait_for_it() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let size = webrender_api::units::DeviceIntSize::new(100, 100);
    let svg_id = Uuid::from_u128(1);

    let image_id = load_svg(&cache, &key_receiver, &url);
    // This cannot end by itself, because nobody answers the request for image keys.
    assert!(matches!(
        cache.rasterize_vector_image(image_id, size, Some(svg_id)),
        RasterizationResult::PendingRasterization
    ));
    let (sender, receiver) = unbounded();
    cache.add_rasterization_complete_listener(
        TEST_PIPELINE_ID,
        image_id,
        size,
        Box::new(move |message| {
            if let ImageCacheResponseMessage::VectorImageRasterizationComplete(response) = message {
                let _ = sender.send((response.image_id, response.requested_size));
            }
        }),
    );
    assert!(receiver.try_recv().is_err());

    assert!(cache.evict_inline_svg_picture(&url, &mock_origin(), &svg_id));
    assert_eq!(receiver.try_recv(), Ok((image_id, size)));
}

#[test]
fn test_svg_rasterize_zero_size_fallback() {
    let (cache, key_receiver) = create_test_image_cache();
    let url = ServoUrl::parse("http://example.com/image.svg").unwrap();
    let origin = mock_origin();

    let id = match cache.get_cached_image_status(url.clone(), &origin, None) {
        ImageCacheResult::ReadyForRequest(id) => id,
        _ => panic!("Expected ReadyForRequest"),
    };

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponse(
            create_request_id(),
            Ok(create_test_metadata(Some(mime::IMAGE_SVG))),
        ),
    );

    let svg_bytes = svg_image_bytes();
    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseChunk(create_request_id(), svg_bytes.into()),
    );

    cache.notify_pending_response(
        id,
        FetchResponseMsg::ProcessResponseEOF(create_request_id(), Ok(()), create_timing()),
    );

    let vec_img = loop {
        handle_pending_key_requests(&cache, &key_receiver);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let result = cache.get_cached_image_status(url.clone(), &origin, None);
        let ImageCacheResult::Available(ImageOrMetadataAvailable::ImageAvailable { image, .. }) =
            result
        else {
            continue;
        };

        let net_traits::image_cache::Image::Vector(vec_img) = image else {
            panic!("Expected vector image");
        };
        break vec_img;
    };

    let size = webrender_api::units::DeviceIntSize::new(0, 100);
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    let size = webrender_api::units::DeviceIntSize::new(100, 0);
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));
    let size = webrender_api::units::DeviceIntSize::new(0, 0);
    assert!(matches!(
        cache.rasterize_vector_image(vec_img.id, size, None),
        RasterizationResult::PendingRasterization
    ));

    assert!(matches!(
        cache.rasterize_vector_image(net_traits::image_cache::PendingImageId(99999), size, None),
        RasterizationResult::InvalidSvgParameters
    ));
}
