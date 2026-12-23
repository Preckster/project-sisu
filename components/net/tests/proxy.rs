// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The proxy configuration and the door (`docs/design/proxy.md`, XT6).

use std::ffi::OsString;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use embedder_traits::AuthenticationResponse;
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::connector::{CACertificates, create_http_client, create_tls_config};
use net::door::{ProxyAddress, ProxyConfig, Refusal, Route};
use net::embedder::NetToEmbedderMsg;
use net::fetch::methods::{FetchContext, WebSocketChannel};
use net::test_util::{Server, make_server, make_ssl_server};
use net_traits::NetworkError;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{
    CredentialsMode, Destination, Referrer, RequestBuilder, RequestMode, TraversableForUserPrompts,
};
use net_traits::response::Response;
use parking_lot::Mutex;
use servo_base::generic_channel::lazy_callback;
use servo_base::id::{TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use servo_url::ServoUrl;

use crate::{
    create_generic_embedder_proxy_and_receiver, fetch_with_context, mock_origin, new_fetch_context,
};

/// A configuration in the mode `system`, with these environment variables and no others.
fn system(variables: &[(&str, &str)]) -> ProxyConfig {
    ProxyConfig::new("system", "", "", |name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| OsString::from(value))
    })
}

fn manual(url: &str, bypass: &str) -> ProxyConfig {
    ProxyConfig::new("manual", url, bypass, |_| {
        panic!("the environment is read in the mode `system` only")
    })
}

/// The route of `http:` and of `https:`.
fn routes(config: &ProxyConfig) -> (Route, Route) {
    (
        config.route(false, "example.org").clone(),
        config.route(true, "example.org").clone(),
    )
}

fn proxy(uri: &str) -> Route {
    Route::Proxy(ProxyAddress {
        uri: uri.parse().unwrap(),
        authorization: None,
    })
}

fn both(route: Route) -> (Route, Route) {
    (route.clone(), route)
}

#[test]
fn test_proxy_modes() {
    let environment = |name: &str| (name == "http_proxy").then(|| OsString::from("env:1"));
    let config = |mode, url| routes(&ProxyConfig::new(mode, url, "", environment));

    assert_eq!(config("none", "http://pref:2"), both(Route::Direct));
    assert_eq!(
        config("manual", "http://pref:2"),
        both(proxy("http://pref:2"))
    );
    assert_eq!(
        config("manual", ""),
        both(Route::Refuse(Refusal::Unreadable))
    );
    assert_eq!(
        config("manual", "http://user:secret@pref:2"),
        both(Route::Refuse(Refusal::PasswordInPreference))
    );
    for mode in ["system", ""] {
        assert_eq!(
            config(mode, "http://pref:2"),
            (proxy("http://env:1"), Route::Refuse(Refusal::NotNamed))
        );
    }
    for mode in ["refuse", "Manual", "direct"] {
        assert_eq!(
            config(mode, "http://pref:2"),
            both(Route::Refuse(Refusal::Mode)),
            "{mode}"
        );
    }
    assert_eq!(routes(&ProxyConfig::direct()), both(Route::Direct));
}

#[test]
fn test_proxy_environment() {
    let not_named = Route::Refuse(Refusal::NotNamed);

    // No proxy variable.
    assert_eq!(routes(&system(&[])), both(Route::Direct));
    assert_eq!(routes(&system(&[("no_proxy", "a")])), both(Route::Direct));
    assert_eq!(routes(&system(&[("http_proxy", "")])), both(Route::Direct));

    // Any variable: each pair takes its own, or else `all_proxy`, or else nothing leaves.
    assert_eq!(
        routes(&system(&[("http_proxy", "h:1")])),
        (proxy("http://h:1"), not_named.clone())
    );
    assert_eq!(
        routes(&system(&[("https_proxy", "s:2")])),
        (not_named, proxy("http://s:2"))
    );
    assert_eq!(
        routes(&system(&[("all_proxy", "a:3")])),
        both(proxy("http://a:3"))
    );
    assert_eq!(
        routes(&system(&[("all_proxy", "a:3"), ("http_proxy", "h:1")])),
        (proxy("http://h:1"), proxy("http://a:3"))
    );
    assert_eq!(
        routes(&system(&[("all_proxy", "a:3"), ("https_proxy", "s:2")])),
        (proxy("http://a:3"), proxy("http://s:2"))
    );
    // A value of its own that cannot be read is not replaced by `all_proxy`.
    assert_eq!(
        routes(&system(&[
            ("all_proxy", "a:3"),
            ("http_proxy", "socks://h")
        ])),
        (Route::Refuse(Refusal::UnknownScheme), proxy("http://a:3"))
    );

    // Either case; the small letters win, unless that variable is empty.
    assert_eq!(
        routes(&system(&[("HTTP_PROXY", "h:1"), ("HTTPS_PROXY", "s:2")])),
        (proxy("http://h:1"), proxy("http://s:2"))
    );
    assert_eq!(
        routes(&system(&[("ALL_PROXY", "a:3")])),
        both(proxy("http://a:3"))
    );
    assert_eq!(
        routes(&system(&[("all_proxy", "low:1"), ("ALL_PROXY", "up:2")])),
        both(proxy("http://low:1"))
    );
    assert_eq!(
        routes(&system(&[("all_proxy", ""), ("ALL_PROXY", "up:2")])),
        both(proxy("http://up:2"))
    );
}

#[cfg(unix)]
#[test]
fn test_proxy_environment_that_is_not_text() {
    use std::os::unix::ffi::OsStringExt;

    let config = ProxyConfig::new("system", "", "", |name| {
        (name == "http_proxy").then(|| OsString::from_vec(vec![b'h', 0xff]))
    });
    assert_eq!(
        routes(&config),
        (
            Route::Refuse(Refusal::Unreadable),
            Route::Refuse(Refusal::NotNamed)
        )
    );
}

#[test]
fn test_proxy_addresses() {
    let read = |value| routes(&manual(value, "")).0;

    for (value, uri) in [
        ("proxy:3128", "http://proxy:3128"),
        ("http://proxy:3128/", "http://proxy:3128"),
        ("HTTP://Proxy:3128", "http://proxy:3128"),
        ("http://proxy", "http://proxy:80"),
        (" proxy:80 ", "http://proxy:80"),
        ("192.0.2.1:8080", "http://192.0.2.1:8080"),
        ("http://[2001:db8::1]:8080", "http://[2001:db8::1]:8080"),
    ] {
        assert_eq!(read(value), proxy(uri), "{value}");
    }

    for (value, reason) in [
        ("https://proxy:3128", Refusal::TlsToProxy),
        ("socks5://proxy", Refusal::Socks),
        ("socks5h://proxy", Refusal::Socks),
        ("socks4://proxy", Refusal::UnknownScheme),
        ("socks://proxy", Refusal::UnknownScheme),
        ("ftp://proxy", Refusal::UnknownScheme),
        ("http://", Refusal::Unreadable),
        ("http:///proxy", Refusal::Unreadable),
        ("http://:3128", Refusal::Unreadable),
        ("proxy:65536", Refusal::Unreadable),
        ("proxy:0", Refusal::Unreadable),
        ("proxy:port", Refusal::Unreadable),
        ("pro xy:3128", Refusal::Unreadable),
    ] {
        assert_eq!(read(value), Route::Refuse(reason), "{value}");
    }
}

#[test]
fn test_proxy_password_of_a_variable_is_used_and_not_printed() {
    let authorization = |value| match routes(&system(&[("all_proxy", value)])).0 {
        Route::Proxy(address) => address.authorization,
        route => panic!("{route:?}"),
    };

    // "user:p@ss", and a user name alone.
    let with_password = authorization("http://user:p%40ss@proxy:1").unwrap();
    assert_eq!(with_password, "Basic dXNlcjpwQHNz");
    assert!(with_password.is_sensitive());
    assert_eq!(authorization("user@proxy:1").unwrap(), "Basic dXNlcjo=");
    assert_eq!(authorization("proxy:1"), None);

    let printed = format!(
        "{:?}",
        system(&[("all_proxy", "http://user:secret@proxy:1")])
    );
    assert!(
        !printed.contains("secret") && !printed.contains("dXNlcjpzZWNyZXQ"),
        "{printed}"
    );
}

#[test]
fn test_proxy_exceptions() {
    let list = "example.com, .dot.test,*.star.test,192.0.2.7,198.51.100.0/24,[2001:db8::1],\
                2001:db8:1::/48,bücher.test,*,a.*,10.1.*,host:80";
    let config = manual("proxy:1", list);
    let direct = |host: &str| *config.route(false, host) == Route::Direct;

    for host in [
        "example.com",
        "a.b.EXAMPLE.com",
        "dot.test",
        "a.dot.test",
        "star.test",
        "a.star.test",
        "192.0.2.7",
        "198.51.100.200",
        "[2001:db8::1]",
        "[2001:db8:1::5]",
        "xn--bcher-kva.test",
    ] {
        assert!(direct(host), "{host}");
        assert_eq!(*config.route(true, host), Route::Direct, "{host}");
    }
    for host in [
        "notexample.com",
        "example.com.invalid",
        "192.0.2.8",
        "198.51.101.1",
        "[2001:db8::2]",
        "a.b",
        "10.1.2.3",
        "host",
        // Nothing covers these unless the person wrote it.
        "localhost",
        "127.0.0.1",
        "[::1]",
        "192.168.1.1",
        // An entry with `*` is ignored, not taken as a name.
        "*",
        "a.*",
        "b.a.*",
    ] {
        assert!(!direct(host), "{host}");
    }

    // A range is never filled by looking a name up, and a name never covers an address.
    let config = manual("proxy:1", "127.0.0.0/8,1");
    assert_ne!(*config.route(false, "localhost"), Route::Direct);
    assert_ne!(*config.route(false, "10.0.0.1"), Route::Direct);

    // `no_proxy` is read in the same way, and `*` does not send everything directly.
    let config = system(&[("all_proxy", "proxy:1"), ("NO_PROXY", "*,example.com")]);
    assert_eq!(*config.route(false, "example.com"), Route::Direct);
    assert_eq!(*config.route(false, "example.org"), proxy("http://proxy:1"));

    // An exception opens no way for a scheme that is refused.
    let config = system(&[("http_proxy", "proxy:1"), ("no_proxy", "example.com")]);
    assert_eq!(
        *config.route(true, "example.com"),
        Route::Refuse(Refusal::NotNamed)
    );
}

/// A proxy that reads one request head for each reply, and records it.
fn fake_proxy(replies: &'static [&'static str]) -> (String, Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            for reply in replies {
                let Some(head) = read_head(&mut stream) else {
                    break;
                };
                let _ = sender.send(head);
                let _ = stream.write_all(reply.as_bytes());
            }
        }
    });
    (address, receiver)
}

fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).ok()?;
        head.push(byte[0]);
    }
    String::from_utf8(head).ok()
}

/// A destination that can be reached directly, and counts how often somebody does.
fn trap() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            counted.fetch_add(1, Ordering::SeqCst);
            drop(stream);
        }
    });
    (port, count)
}

/// An address on this computer where nothing listens.
fn nothing_listens() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().to_string()
}

fn context(config: ProxyConfig) -> FetchContext {
    let mut context = new_fetch_context(None, None, None);
    let state = Arc::get_mut(&mut context.state).unwrap();
    let config = Arc::new(config);
    state.client = create_http_client(
        create_tls_config(
            CACertificates::Default,
            false,
            state.override_manager.clone(),
        ),
        config.clone(),
    );
    state.proxy = config;
    context
}

fn get(config: ProxyConfig, url: &str) -> Response {
    let url = ServoUrl::parse(url).unwrap();
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(url),
        Referrer::NoReferrer,
    )
    .origin(mock_origin())
    .policy_container(Default::default())
    .build();
    fetch_with_context(request, &mut context(config))
}

fn open_websocket(config: ProxyConfig, url: &str) -> Response {
    let url = ServoUrl::parse(url).unwrap();
    // As `resource_thread` hands it to fetch: `ws:` as `http:`, `wss:` as `https:`.
    let mut as_http = url.clone();
    let scheme = if url.scheme() == "ws" {
        "http"
    } else {
        "https"
    };
    as_http.as_mut_url().set_scheme(scheme).unwrap();
    let request = RequestBuilder::new(
        None,
        UrlWithBlobClaim::from_url_without_having_claimed_blob(as_http),
        Referrer::NoReferrer,
    )
    .origin(mock_origin())
    .policy_container(Default::default())
    .mode(RequestMode::WebSocket {
        protocols: vec![],
        original_url: url,
    })
    .build();

    let mut context = context(config);
    // Kept until the fetch is over: without it the page would seem to have closed the socket.
    let (_from_page, to_network) = lazy_callback();
    context.websocket_chan = Some(Arc::new(Mutex::new(WebSocketChannel::new(
        profile_traits::generic_callback::GenericCallback::new(|_| {}).unwrap(),
        Some(to_network),
    ))));
    fetch_with_context(request, &mut context)
}

const TUNNEL: &str = "HTTP/1.1 200 Connection established\r\n\r\n";

const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

/// The lines of a request head that start with one of `names`, in any case. They are sorted:
/// the order of the headers means nothing.
fn lines_named<'a>(head: &'a str, names: &[&str]) -> Vec<&'a str> {
    let mut lines: Vec<&str> = head
        .split("\r\n")
        .filter(|line| {
            names.iter().any(|name| {
                line.split_once(':')
                    .is_some_and(|(found, _)| found.eq_ignore_ascii_case(name))
            })
        })
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn test_http_is_asked_of_the_proxy_in_absolute_form() {
    for (url, line, host) in [
        (
            "http://destination.invalid/page?q=1",
            "GET http://destination.invalid/page?q=1 HTTP/1.1",
            "destination.invalid",
        ),
        (
            "http://destination.invalid:8001/",
            "GET http://destination.invalid:8001/ HTTP/1.1",
            "destination.invalid:8001",
        ),
        // Neither the user name and password of the address nor the fragment is for the proxy.
        (
            "http://name:word@destination.invalid/page#part",
            "GET http://destination.invalid/page HTTP/1.1",
            "destination.invalid",
        ),
    ] {
        let (address, heads) = fake_proxy(&[OK]);
        let proxy = format!("http://user:secret@{address}");
        // Only the proxy can answer for this name.
        let response = get(system(&[("http_proxy", &proxy)]), url);
        assert!(response.get_network_error().is_none(), "{response:?}");

        let head = heads.recv().unwrap();
        assert_eq!(head.split("\r\n").next(), Some(line), "{head}");
        assert_eq!(
            lines_named(&head, &["host", "proxy-authorization"]),
            [
                format!("Host: {host}").as_str(),
                "Proxy-Authorization: Basic dXNlcjpzZWNyZXQ="
            ],
            "{head}"
        );
    }
}

#[test]
fn test_https_is_tunnelled_to_the_port_of_the_destination() {
    for (url, authority) in [
        (
            "https://destination.invalid/page",
            "destination.invalid:443",
        ),
        (
            "https://destination.invalid:8443/page",
            "destination.invalid:8443",
        ),
    ] {
        let (address, heads) = fake_proxy(&[TUNNEL]);
        let proxy = format!("http://user:secret@{address}");
        get(system(&[("https_proxy", &proxy)]), url);

        assert_eq!(
            heads.recv().unwrap(),
            format!(
                "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\n\
                 Proxy-Authorization: Basic dXNlcjpzZWNyZXQ=\r\n\r\n"
            )
        );
    }
}

#[test]
fn test_the_password_of_the_proxy_is_not_given_to_a_destination() {
    // The destination is an exception, so the request goes to it directly.
    let (address, heads) = fake_proxy(&[OK]);
    let dead = format!("http://user:secret@{}", nothing_listens());
    let response = get(
        system(&[("http_proxy", &dead), ("no_proxy", "127.0.0.1")]),
        &format!("http://{address}/page"),
    );
    assert!(response.get_network_error().is_none(), "{response:?}");

    let head = heads.recv().unwrap();
    assert!(head.starts_with("GET /page HTTP/1.1\r\n"), "{head}");
    assert!(
        lines_named(&head, &["proxy-authorization", "authorization"]).is_empty(),
        "{head}"
    );
}

/// A 407 to a request that the proxy was asked to forward is the proxy's own. It fails the
/// request: it is not a page, and the password prompt for it is not built.
#[test]
fn test_a_407_of_the_proxy_fails_a_forwarded_request() {
    let (address, _heads) = fake_proxy(&["HTTP/1.1 407 Proxy Authentication Required\r\n\
         Proxy-Authenticate: Basic\r\nContent-Length: 0\r\n\r\n"]);
    let response = get(manual(&address, ""), "http://destination.invalid/");
    assert_eq!(
        response.get_network_error(),
        Some(&NetworkError::HttpError(
            "The proxy asks for a user name and password, or did not accept them, so the \
             page was not loaded."
                .into()
        ))
    );
}

/// A proxy that opens a tunnel to `port` on this computer, whatever it is asked for.
fn tunnel_to(port: u16) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut from_browser = stream.unwrap();
            let head = read_head(&mut from_browser).unwrap();
            assert!(head.starts_with("CONNECT "), "{head}");
            let mut to_site = TcpStream::connect(("localhost", port)).unwrap();
            from_browser.write_all(TUNNEL.as_bytes()).unwrap();
            let mut from_site = to_site.try_clone().unwrap();
            let mut to_browser = from_browser.try_clone().unwrap();
            std::thread::spawn(move || std::io::copy(&mut from_browser, &mut to_site));
            std::thread::spawn(move || std::io::copy(&mut from_site, &mut to_browser));
        }
    });
    address
}

/// A site that answers 407 to everything, and how often it was asked.
fn site_of_407(tls: bool) -> (Server, UrlWithBlobClaim, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    let handler =
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            counted.fetch_add(1, Ordering::SeqCst);
            *response.status_mut() = http::StatusCode::PROXY_AUTHENTICATION_REQUIRED;
            response.headers_mut().insert(
                http::header::PROXY_AUTHENTICATE,
                http::HeaderValue::from_static("Basic"),
            );
        };
    let (server, url) = if tls {
        let (server, url) = make_ssl_server(handler);
        let mut url = url.url();
        url.as_mut_url().set_scheme("https").unwrap();
        (
            server,
            UrlWithBlobClaim::from_url_without_having_claimed_blob(url),
        )
    } else {
        make_server(handler)
    };
    (server, url, count)
}

/// A navigation to a site that answers 407, by somebody who would type a password at the first
/// prompt. Returns the response, how many prompts were opened, and the context.
fn navigate_to_407(
    config: ProxyConfig,
    server: &Server,
    url: UrlWithBlobClaim,
    traversable: TraversableForUserPrompts,
) -> (Response, usize, FetchContext) {
    let mut request = RequestBuilder::new(Some(TEST_WEBVIEW_ID), url, Referrer::NoReferrer)
        .destination(Destination::Document)
        .mode(RequestMode::Navigate)
        .origin(mock_origin())
        .pipeline_id(Some(TEST_PIPELINE_ID))
        .credentials_mode(CredentialsMode::Include)
        .policy_container(Default::default())
        .build();
    request.traversable_for_user_prompts = traversable;

    let mut context = context(config);
    let (embedder_proxy, messages) = create_generic_embedder_proxy_and_receiver();
    let state = Arc::get_mut(&mut context.state).unwrap();
    state.embedder_proxy = embedder_proxy;
    // The certificate of the test server is self-signed.
    for certificate in server.certificates.iter().flatten() {
        state.override_manager.add_override(certificate);
    }
    let prompts = Arc::new(AtomicUsize::new(0));
    let counted = prompts.clone();
    std::thread::spawn(move || {
        while let Ok(message) = messages.recv() {
            if let NetToEmbedderMsg::RequestAuthentication(_, _, _, sender) = message {
                // Only once, so that a browser that prompts does not do it for ever.
                let first = counted.fetch_add(1, Ordering::SeqCst) == 0;
                let _ = sender.send(first.then(|| AuthenticationResponse {
                    username: "name".into(),
                    password: "secret".into(),
                }));
            }
        }
    });

    let response = fetch_with_context(request, &mut context);
    (response, prompts.load(Ordering::SeqCst), context)
}

fn assert_a_407_of_a_site_is_an_ordinary_answer(
    tls: bool,
    config: impl FnOnce(u16) -> ProxyConfig,
) {
    let (server, url, asked) = site_of_407(tls);
    let config = config(url.url().port().unwrap());
    let traversable = TraversableForUserPrompts::TraversableNavigable(Default::default());
    let (response, prompts, context) = navigate_to_407(config, &server, url, traversable);
    server.close();

    assert_eq!(prompts, 0);
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert!(context.state.auth_cache.read().entries.is_empty());
    assert!(response.get_network_error().is_none(), "{response:?}");
    assert_eq!(
        response.actual_response().status,
        http::StatusCode::PROXY_AUTHENTICATION_REQUIRED
    );
}

#[test]
fn test_a_407_of_a_site_opens_no_prompt_without_a_proxy() {
    assert_a_407_of_a_site_is_an_ordinary_answer(false, |_| ProxyConfig::direct());
}

#[test]
fn test_a_407_of_a_site_opens_no_prompt_with_an_exception() {
    assert_a_407_of_a_site_is_an_ordinary_answer(false, |_| {
        manual(&nothing_listens(), "localhost")
    });
}

#[test]
fn test_a_407_of_a_site_opens_no_prompt_inside_a_tunnel() {
    assert_a_407_of_a_site_is_an_ordinary_answer(true, |port| manual(&tunnel_to(port), ""));
}

/// Step 15.1 of HTTP-network-or-cache fetch: without a window to prompt in, it is an error.
#[test]
fn test_a_407_of_a_site_is_a_network_error_without_a_window() {
    let (server, url, _) = site_of_407(false);
    let traversable = TraversableForUserPrompts::NoTraversable;
    let (response, prompts, _) = navigate_to_407(ProxyConfig::direct(), &server, url, traversable);
    server.close();

    assert_eq!(prompts, 0);
    assert!(response.get_network_error().is_some(), "{response:?}");
}

/// What the proxy answers for an `http:` address, an error too, is the answer to the request.
#[test]
fn test_an_error_of_the_proxy_to_a_forwarded_request_is_its_answer() {
    let (address, _heads) =
        fake_proxy(&["HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"]);
    let (port, reached) = trap();
    let response = get(manual(&address, ""), &format!("http://127.0.0.1:{port}/"));
    assert_eq!(
        response.actual_response().status,
        http::StatusCode::BAD_GATEWAY
    );
    assert_eq!(reached.load(Ordering::SeqCst), 0);
}

#[test]
fn test_fetch_of_an_exception_is_direct() {
    let (port, reached) = trap();
    let dead = nothing_listens();
    get(
        manual(&dead, "127.0.0.1"),
        &format!("http://127.0.0.1:{port}/"),
    );
    assert!(reached.load(Ordering::SeqCst) > 0);
}

#[test]
fn test_a_proxy_that_fails_never_leads_to_a_direct_connection() {
    let failing = [
        nothing_listens(),
        fake_proxy(&["HTTP/1.1 407 Proxy Authentication Required\r\n\r\n"]).0,
        fake_proxy(&["this is not HTTP\r\n\r\n"]).0,
        fake_proxy(&[""]).0,
    ];
    let (port, reached) = trap();
    let mut configs: Vec<ProxyConfig> = failing.iter().map(|proxy| manual(proxy, "")).collect();
    // And nothing to use at all: refused, or no proxy named for the scheme.
    configs.push(manual("socks5://127.0.0.1:1", "127.0.0.1"));
    configs.push(ProxyConfig::new("refuse", "", "", |_| None));

    for config in configs {
        for scheme in ["http", "https"] {
            let url = format!("{scheme}://127.0.0.1:{port}/");
            let response = get(config.clone(), &url);
            assert!(response.get_network_error().is_some(), "{config:?} {url}");
        }
        for scheme in ["ws", "wss"] {
            let url = format!("{scheme}://127.0.0.1:{port}/");
            let response = open_websocket(config.clone(), &url);
            assert!(response.get_network_error().is_some(), "{config:?} {url}");
        }
    }
    for url in [
        format!("https://127.0.0.1:{port}/"),
        format!("wss://127.0.0.1:{port}/"),
    ] {
        let config = system(&[("http_proxy", "127.0.0.1:1")]);
        if url.starts_with("wss") {
            open_websocket(config, &url);
        } else {
            get(config, &url);
        }
    }
    assert_eq!(reached.load(Ordering::SeqCst), 0);
}

#[test]
fn test_a_refused_request_says_why() {
    for (config, words) in [
        (
            system(&[("all_proxy", "socks5://user:secret@127.0.0.1:1")]),
            "Nothing was sent, because the proxy that is set is a SOCKS5 proxy, which this \
             browser cannot use yet.",
        ),
        (
            manual("http://user:secret@127.0.0.1:1", ""),
            "Nothing was sent, because the proxy setting holds a password, which is not allowed \
             there.",
        ),
    ] {
        for url in ["http://page.invalid/", "https://page.invalid/"] {
            let response = get(config.clone(), url);
            assert_eq!(
                response.get_network_error(),
                Some(&NetworkError::HttpError(words.into())),
                "{url}"
            );
        }
    }
}

#[test]
fn test_websocket_goes_through_the_proxy() {
    // The connector looks only at the scheme to choose between the two values.
    for (url, variable, connect) in [
        (
            "ws://destination.invalid/chat",
            "http_proxy",
            "CONNECT destination.invalid:80 ",
        ),
        (
            "wss://destination.invalid/chat",
            "https_proxy",
            "CONNECT destination.invalid:443 ",
        ),
        (
            "ws://destination.invalid:8001/chat",
            "http_proxy",
            "CONNECT destination.invalid:8001 ",
        ),
    ] {
        let (address, heads) = fake_proxy(&[TUNNEL, "HTTP/1.1 403 Forbidden\r\n\r\n"]);
        open_websocket(system(&[(variable, &address)]), url);
        let head = heads.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(head.starts_with(connect), "{url}: {head}");
        if url.starts_with("ws:") {
            let handshake = heads.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(handshake.starts_with("GET /chat "), "{handshake}");
        }
    }
}

#[test]
fn test_websocket_without_a_proxy_is_direct() {
    let (port, reached) = trap();
    open_websocket(ProxyConfig::direct(), &format!("ws://127.0.0.1:{port}/"));
    assert!(reached.load(Ordering::SeqCst) > 0);
}

#[test]
fn test_proxy_configuration_of_the_preferences() {
    let before = servo_config::prefs::get().clone();
    let mut preferences = before.clone();
    preferences.network_proxy_mode = "manual".into();
    preferences.network_proxy_url = "proxy:1".into();
    preferences.network_proxy_bypass = "example.com".into();
    servo_config::prefs::set(preferences);
    let config = ProxyConfig::from_preferences();
    servo_config::prefs::set(before);

    assert_eq!(routes(&config), both(proxy("http://proxy:1")));
    assert_eq!(*config.route(false, "example.com"), Route::Direct);
}
