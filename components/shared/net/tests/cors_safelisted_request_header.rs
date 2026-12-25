/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#[test]
fn test_is_cors_safelisted_request_range() {
    use net_traits::request::is_cors_safelisted_request_range;

    assert!(is_cors_safelisted_request_range(b"bytes=100-200"));
    assert!(is_cors_safelisted_request_range(b"bytes=200-"));
    assert!(!is_cors_safelisted_request_range(b"bytes=abc-def"));
    assert!(!is_cors_safelisted_request_range(b""));
}

/// <https://fetch.spec.whatwg.org/#cors-unsafe-request-header-byte>
#[test]
fn test_cors_safelisted_content_type_refuses_every_unsafe_byte() {
    use net_traits::request::is_cors_safelisted_request_content_type;

    for byte in 0..=u8::MAX {
        let unsafe_byte =
            (byte < 0x20 && byte != b'\t') || b"\"():<>?@[\\]{}".contains(&byte) || byte == 0x7f;
        let mut value = b"text/plain;a=b".to_vec();
        value.push(byte);
        assert_eq!(
            is_cors_safelisted_request_content_type(&value),
            !unsafe_byte,
            "byte {byte:#04x}"
        );
    }
}

/// <https://mimesniff.spec.whatwg.org/#parsing-a-mime-type>
#[test]
fn test_cors_safelisted_content_type_leaves_out_bad_parameters() {
    use net_traits::request::is_cors_safelisted_request_content_type;

    for value in [
        &b"text/plain;sss"[..],
        b"text/plain;",
        b"text/plain;=b",
        b"text/plain;a=",
        b"text/plain;a b=c;d",
        b"multipart/form-data; boundary",
        b"application/x-www-form-urlencoded;sss",
        // A byte above 0x7F is read as one code point, and need not be UTF-8.
        b"text/plain;a=\xff",
        b"text/plain;\x80",
    ] {
        assert!(
            is_cors_safelisted_request_content_type(value),
            "{}",
            value.escape_ascii()
        );
    }
}

#[test]
fn test_cors_safelisted_content_type_reads_the_essence() {
    use net_traits::request::is_cors_safelisted_request_content_type;

    for value in [
        "text/plain",
        "TEXT/Plain",
        " \ttext/plain \t",
        "text/plain ;charset=utf-8",
        "multipart/form-data",
        "application/x-www-form-urlencoded",
    ] {
        assert!(
            is_cors_safelisted_request_content_type(value.as_bytes()),
            "{value:?}"
        );
    }

    for value in [
        // Not a MIME type.
        "",
        "text",
        "text;plain",
        "text/",
        "/plain",
        "text /plain",
        "text/ plain",
        "text/pl ain",
        "text/plain, text/plain",
        "text/plain\u{e9}",
        // Another essence.
        "text/html",
        "text/plainx",
        "application/json;sss",
        "multipart/mixed",
        "text/html;text/plain",
    ] {
        assert!(
            !is_cors_safelisted_request_content_type(value.as_bytes()),
            "{value:?}"
        );
    }
}

#[test]
fn test_cors_safelisted_content_type_is_at_most_128_bytes() {
    use net_traits::request::is_cors_safelisted_request_header;

    let prefix = "text/plain;";
    let longest = format!("{prefix}{}", "s".repeat(128 - prefix.len()));
    let too_long = format!("{longest}s");

    assert!(is_cors_safelisted_request_header(&"content-type", &longest));
    assert!(!is_cors_safelisted_request_header(
        &"content-type",
        &too_long
    ));
}
