// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// Parts of this file are taken from Servo's components/net/connector.rs
// (the Servo Project Developers), under the same licence.

//! The door (`docs/design/proxy.md`, rule XP1): the one place that opens a connection to another
//! computer, that looks up the name it connects to, and that reads the proxy configuration.
//! The HTTP connector and WebSocket both come through here.
//!
//! While a proxy is configured there is no other way out: a proxy that fails, or a configuration
//! that cannot be read, fails the request (XP2, XP3).

use std::ffi::OsString;
use std::fmt;
use std::io::IoSlice;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use futures::task::{Context, Poll};
use futures::{Future, TryFutureExt};
use http::HeaderValue;
use http::uri::{Authority, Uri as Destination};
use hyper::rt::{Read, ReadBufCursor, Write};
use hyper_util::client::legacy::connect::proxy::{SocksV5, Tunnel};
use hyper_util::client::legacy::connect::{
    Connected, Connection, HttpConnector as HyperHttpConnector,
};
use hyper_util::rt::TokioIo;
use ipnet::IpNet;
use log::warn;
use percent_encoding::percent_decode_str;
use servo_config::{pref, prefs};
use tokio::net::TcpStream;
use tower::Service;
use url::{Host, Url};

use crate::connections::{ConnectionLimits, Counted, site_of};
use crate::connector::ConnectionError;
use crate::hosts::replace_host;

/// Why nothing may leave for a scheme (XP3). The texts name no address: it may hold a password.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// The mode is `refuse`, or a value that is not known.
    Mode,
    /// The environment names a proxy, but none for this scheme.
    NotNamed,
    /// The address has no host, no usable port, or cannot be read at all.
    Unreadable,
    /// A scheme of proxy address that is not offered.
    UnknownScheme,
    /// `https://`: TLS to the proxy is not built.
    TlsToProxy,
    /// A password in the address of the preference, where none is allowed (XP9).
    PasswordInPreference,
    /// A `.onion` name that only the system's resolver could be asked for (XP8).
    Onion,
    /// A `file:` address that names another computer, while the connection is not direct (XP16).
    FileOfAnotherComputer,
    /// The proxy did not open the tunnel within the time limit.
    NoAnswer,
    /// The proxy did not accept the user name and password.
    PasswordRejected,
}

/// What a person is told when a request is refused.
impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = match self {
            Self::Mode => {
                "the proxy setting says to send nothing, or is not one this browser knows"
            },
            Self::NotNamed => "the system names a proxy, but none for this kind of address",
            Self::Unreadable => "the address of the proxy that is set cannot be read",
            Self::UnknownScheme => {
                "the proxy that is set is of a kind that this browser cannot use"
            },
            Self::TlsToProxy => {
                "the proxy that is set asks for an encrypted connection to it, which this \
                 browser cannot use yet"
            },
            Self::PasswordInPreference => {
                "the proxy setting holds a password, which is not allowed there"
            },
            Self::Onion => {
                "an .onion name is never looked up by this computer, and only a proxy can reach it"
            },
            Self::FileOfAnotherComputer => {
                "a file on another computer cannot be opened while a proxy is set"
            },
            Self::NoAnswer => "the proxy did not answer in time",
            Self::PasswordRejected => "the proxy did not accept the user name and password",
        };
        write!(formatter, "Nothing was sent, because {why}.")
    }
}

impl std::error::Error for Refusal {}

/// A proxy that can be used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProxyAddress {
    /// The host and port of the proxy itself. The scheme is `http` whatever the proxy speaks,
    /// since the URI only says where to connect to.
    pub uri: Destination,
    pub protocol: Protocol,
}

/// What a proxy speaks, with what it takes to log in to it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Protocol {
    /// HTTP. The proxy is asked to forward `http:` requests, and to open a `CONNECT` tunnel for
    /// everything else.
    Http {
        /// The `Proxy-Authorization` value. Marked sensitive, so it is not printed.
        authorization: Option<HeaderValue>,
    },
    /// SOCKS5, which opens a tunnel for everything.
    Socks5 { credentials: Option<Credentials> },
}

/// A user name and password for a SOCKS5 proxy.
#[derive(Clone, Eq, PartialEq)]
pub struct Credentials {
    user: String,
    password: String,
}

/// Neither is printed (XP9).
impl fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Credentials(..)")
    }
}

/// What happens to the requests of one of the two pairs of schemes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Route {
    Direct,
    Proxy(ProxyAddress),
    Refuse(Refusal),
}

/// A destination that the person wrote down as not using the proxy (XP7).
#[derive(Clone, Debug)]
enum Exception {
    /// A host name, which covers the names under it.
    Name(String),
    /// An address, or a range of addresses.
    Range(IpNet),
}

impl Exception {
    /// `None` for an entry that is none of the forms of XP7; `*` is one of those.
    fn parse(entry: &str) -> Option<Self> {
        let entry = entry.trim();
        let entry = entry
            .strip_prefix("*.")
            .or_else(|| entry.strip_prefix('.'))
            .unwrap_or(entry);
        if let Ok(range) = entry.parse::<IpNet>() {
            return Some(Self::Range(range));
        }
        if let Ok(address) = without_brackets(entry).parse::<IpAddr>() {
            return Some(Self::Range(address.into()));
        }
        if entry.contains('*') {
            return None;
        }
        match Host::parse(entry) {
            Ok(Host::Domain(name)) => Some(Self::Name(name)),
            _ => None,
        }
    }

    /// Whether this covers the host of a destination. A name is matched as text and is never
    /// looked up to see whether it falls in a range.
    fn covers(&self, host: &str) -> bool {
        match (self, without_brackets(host).parse::<IpAddr>()) {
            (Self::Range(range), Ok(address)) => range.contains(&address),
            (Self::Name(name), Err(_)) => {
                let host = host.to_ascii_lowercase();
                host.strip_suffix(name.as_str())
                    .is_some_and(|under| under.is_empty() || under.ends_with('.'))
            },
            _ => false,
        }
    }
}

/// Whether the last part of the name is `onion` (RFC 7686), with or without the closing dot.
fn is_onion(host: &str) -> bool {
    host.trim_end_matches('.')
        .rsplit('.')
        .next()
        .is_some_and(|last| last.eq_ignore_ascii_case("onion"))
}

/// Whether the configuration that the preferences and the environment name is direct, for the
/// parts of the engine that do not hold the configuration (XP12, XP15).
pub fn configured_as_direct() -> bool {
    ProxyConfig::new(
        &pref!(network_proxy_mode),
        &pref!(network_proxy_url),
        &pref!(network_proxy_bypass),
        |name| std::env::var_os(name),
    )
    .is_direct()
}

fn without_brackets(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host)
}

/// Read `[scheme://][user[:password]@]host[:port]`, where the scheme is `http` (the usual one),
/// `socks5` or `socks5h`. The last two mean the same: the proxy looks the names up (XP5).
fn parse_address(value: &str) -> Result<ProxyAddress, Refusal> {
    let value = value.trim();
    let (scheme, rest) = value.split_once("://").unwrap_or(("http", value));
    let socks = match scheme.to_ascii_lowercase().as_str() {
        "http" => false,
        "socks5" | "socks5h" => true,
        "https" => return Err(Refusal::TlsToProxy),
        _ => return Err(Refusal::UnknownScheme),
    };
    // The URL parser skips extra slashes, and would take a path for the host.
    if rest.starts_with(['/', '\\']) {
        return Err(Refusal::Unreadable);
    }
    let url = Url::parse(&format!("http://{rest}")).map_err(|_| Refusal::Unreadable)?;
    let host = url.host_str().ok_or(Refusal::Unreadable)?;
    // The parser drops a port that is the usual one of its scheme. Read as `https:` too, a
    // port 80 that was written is told apart from no port.
    let written = url.port().or_else(|| {
        Url::parse(&format!("https://{rest}"))
            .ok()
            .and_then(|url| url.port())
    });
    // The proxy's own host is looked up by the system, which is never asked for such a name.
    if is_onion(host) {
        return Err(Refusal::Onion);
    }
    let port = written.unwrap_or(if socks { 1080 } else { 80 });
    if port == 0 {
        return Err(Refusal::Unreadable);
    }
    let uri = format!("http://{host}:{port}/")
        .parse()
        .map_err(|_| Refusal::Unreadable)?;

    let credentials = (!url.username().is_empty() || url.password().is_some()).then(|| {
        let decode = |part| percent_decode_str(part).decode_utf8_lossy().into_owned();
        Credentials {
            user: decode(url.username()),
            password: decode(url.password().unwrap_or_default()),
        }
    });
    let protocol = if socks {
        // RFC 1929 gives the length of each one byte, and hyper-util does not check it.
        if credentials.as_ref().is_some_and(|credentials| {
            credentials.user.len() > 255 || credentials.password.len() > 255
        }) {
            return Err(Refusal::Unreadable);
        }
        Protocol::Socks5 { credentials }
    } else {
        Protocol::Http {
            authorization: credentials.map(basic_authorization),
        }
    };

    Ok(ProxyAddress { uri, protocol })
}

fn basic_authorization(credentials: Credentials) -> HeaderValue {
    let credentials = format!("{}:{}", credentials.user, credentials.password);
    let mut value = HeaderValue::from_str(&format!("Basic {}", STANDARD.encode(credentials)))
        .expect("base64 is a valid header value");
    value.set_sensitive(true);
    value
}

/// The proxy configuration (section 2 of the design). The first process holds it.
#[derive(Clone, Debug)]
pub struct ProxyConfig {
    /// For `http:` and `ws:`.
    plain: Route,
    /// For `https:` and `wss:`.
    secure: Route,
    exceptions: Vec<Exception>,
    /// How long a proxy may take to open a tunnel, the connection to it included.
    handshake_limit: Duration,
}

impl ProxyConfig {
    /// No proxy.
    pub fn direct() -> Self {
        Self::both(Route::Direct)
    }

    fn both(route: Route) -> Self {
        Self {
            plain: route.clone(),
            secure: route,
            exceptions: Vec::new(),
            handshake_limit: Duration::from_secs(pref!(network_connection_timeout)),
        }
    }

    /// The same configuration with another time limit for a proxy that opens a tunnel.
    pub fn with_handshake_limit(mut self, limit: Duration) -> Self {
        self.handshake_limit = limit;
        self
    }

    /// The configuration that the preferences and, in the mode `system`, the environment name.
    pub fn from_preferences() -> Self {
        // One reading of the three, so that a change never gives the address of one setting
        // with the exceptions of another. The lock is let go before the environment is read.
        let (mode, url, bypass) = {
            let prefs = prefs::get();
            (
                prefs.network_proxy_mode.clone(),
                prefs.network_proxy_url.clone(),
                prefs.network_proxy_bypass.clone(),
            )
        };
        let config = Self::new(&mode, &url, &bypass, |name| std::env::var_os(name));
        for (schemes, route) in [
            ("http: and ws:", &config.plain),
            ("https: and wss:", &config.secure),
        ] {
            if let Route::Refuse(reason) = route {
                warn!("For {schemes}: {reason}");
            }
        }
        config
    }

    /// The configuration for the values of the three preferences. `variable` reads the
    /// environment, and is asked only in the mode `system`.
    pub fn new(
        mode: &str,
        url: &str,
        bypass: &str,
        variable: impl Fn(&str) -> Option<OsString>,
    ) -> Self {
        match mode {
            "none" => Self::direct(),
            "manual" => {
                let route = match parse_address(url) {
                    Ok(_) if has_password(url) => Route::Refuse(Refusal::PasswordInPreference),
                    Ok(address) => Route::Proxy(address),
                    Err(reason) => Route::Refuse(reason),
                };
                Self {
                    exceptions: parse_exceptions(bypass),
                    ..Self::both(route)
                }
            },
            // Empty is the built-in value of the preference, which nobody has set.
            "system" | "" => Self::from_variables(variable),
            _ => Self::both(Route::Refuse(Refusal::Mode)),
        }
    }

    /// Section 5, the environment. An empty variable counts as not set.
    fn from_variables(variable: impl Fn(&str) -> Option<OsString>) -> Self {
        let read = |name: &str| {
            [name.to_owned(), name.to_ascii_uppercase()]
                .iter()
                .find_map(|name| variable(name).filter(|value| !value.is_empty()))
        };
        let (http, https, all) = (read("http_proxy"), read("https_proxy"), read("all_proxy"));
        if http.is_none() && https.is_none() && all.is_none() {
            return Self::direct();
        }

        let route = |own: Option<OsString>| {
            let Some(value) = own.or_else(|| all.clone()) else {
                return Route::Refuse(Refusal::NotNamed);
            };
            match value
                .to_str()
                .ok_or(Refusal::Unreadable)
                .and_then(parse_address)
            {
                Ok(address) => Route::Proxy(address),
                Err(reason) => Route::Refuse(reason),
            }
        };
        let exceptions = read("no_proxy")
            .and_then(|value| value.into_string().ok())
            .map(|value| parse_exceptions(&value))
            .unwrap_or_default();

        Self {
            plain: route(http),
            secure: route(https),
            exceptions,
            ..Self::direct()
        }
    }

    /// Whether the connection is direct in the sense of section 2: both pairs of schemes go
    /// straight to their destination. A refused one is not direct, and exceptions do not count.
    pub fn is_direct(&self) -> bool {
        self.plain == Route::Direct && self.secure == Route::Direct
    }

    /// What happens to a request for `host`. An exception does not open a way for a scheme that
    /// is refused, nor for a `.onion` name, which only a proxy may be given (XP8).
    pub fn route(&self, secure: bool, host: &str) -> &Route {
        let route = if secure { &self.secure } else { &self.plain };
        let onion = is_onion(host);
        match route {
            Route::Direct if onion => &Route::Refuse(Refusal::Onion),
            Route::Proxy(_) if !onion && self.exceptions.iter().any(|entry| entry.covers(host)) => {
                &Route::Direct
            },
            route => route,
        }
    }

    /// The HTTP proxy that is asked to fetch `url` itself: an `http:` request is sent to it in
    /// absolute form, and not through a tunnel (XP6). `ws:` is tunnelled and does not ask this.
    pub(crate) fn forwarding_proxy(&self, url: &Destination) -> Option<ForwardingProxy<'_>> {
        if url.scheme_str() != Some("http") {
            return None;
        }
        match self.route(false, url.host()?) {
            Route::Proxy(ProxyAddress {
                uri,
                protocol: Protocol::Http { authorization },
            }) => Some(ForwardingProxy {
                uri,
                authorization: authorization.as_ref(),
            }),
            _ => None,
        }
    }
}

/// What it takes to have an HTTP proxy forward a request.
pub(crate) struct ForwardingProxy<'a> {
    uri: &'a Destination,
    pub(crate) authorization: Option<&'a HeaderValue>,
}

fn has_password(value: &str) -> bool {
    let value = value.trim();
    let rest = value.split_once("://").map_or(value, |(_, rest)| rest);
    Url::parse(&format!("http://{rest}")).is_ok_and(|url| url.password().is_some())
}

fn parse_exceptions(list: &str) -> Vec<Exception> {
    list.split(',')
        .filter_map(|entry| {
            if entry.trim() == "*" {
                warn!("The proxy exception \"*\" is ignored: the proxy is used.");
            }
            Exception::parse(entry)
        })
        .collect()
}

/// Opens a TCP connection to the host and port of the URI, looking the name up with the system.
/// Every socket of the browser is made here, and takes its place among the open ones here.
#[derive(Clone)]
struct DirectConnector {
    inner: HyperHttpConnector,
    limits: Arc<ConnectionLimits>,
    /// The site that the next connection counts under, when it is not that of the address: the
    /// destination, for a connection to a proxy.
    site: Option<Arc<str>>,
}

impl DirectConnector {
    fn new(limits: Arc<ConnectionLimits>) -> Self {
        let mut inner = HyperHttpConnector::new();
        inner.enforce_http(false);
        inner.set_happy_eyeballs_timeout(None);
        inner.set_connect_timeout(Some(Duration::from_secs(pref!(network_connection_timeout))));
        Self {
            inner,
            limits,
            site: None,
        }
    }

    fn for_destination(&self, dest: &Destination) -> Self {
        Self {
            site: Some(site_of(dest.host().unwrap_or_default())),
            ..self.clone()
        }
    }
}

/// A TCP connection that the door opened, counted until it is dropped.
pub(crate) type Socket = TokioIo<Counted<TcpStream>>;

type Connecting<T> = Pin<Box<dyn Future<Output = Result<T, ConnectionError>> + Send>>;

impl Service<Destination> for DirectConnector {
    type Response = Socket;
    type Error = ConnectionError;
    type Future = Connecting<Socket>;

    fn call(&mut self, dest: Destination) -> Self::Future {
        let site = self
            .site
            .clone()
            .unwrap_or_else(|| site_of(dest.host().unwrap_or_default()));
        let limits = self.limits.clone();

        // Perform host replacement when making the actual TCP connection.
        let mut new_dest = dest.clone();
        let mut parts = dest.into_parts();

        if let Some(auth) = parts.authority {
            let host = auth.host();
            let host = replace_host(host);

            let authority = if let Some(port) = auth.port() {
                format!("{}:{}", host, port.as_str())
            } else {
                (*host).to_string()
            };

            if let Ok(authority) = Authority::from_maybe_shared(authority) {
                parts.authority = Some(authority);
                if let Ok(dest) = Destination::from_parts(parts) {
                    new_dest = dest
                }
            }
        }

        let mut inner = self.inner.clone();
        Box::pin(async move {
            // The connect timeout starts after the wait.
            let place = limits.place(site).await;
            let stream = inner
                .call(new_dest)
                .await
                .map_err(|error| ConnectionError::HttpError(Box::new(error)))?;
            Ok(TokioIo::new(Counted::new(stream.into_inner(), place)))
        })
    }

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        Ok(()).into()
    }
}

/// A connection that the door opened for the HTTP connector.
pub struct DoorStream {
    stream: Socket,
    /// Whether the other end is a proxy that requests are sent to, rather than the destination or
    /// a tunnel to it. hyper then writes the whole address in the request line.
    to_forwarding_proxy: bool,
}

impl Connection for DoorStream {
    fn connected(&self) -> Connected {
        // hyper asks this once, when the connection is set up (TLS included).
        let handle = self.stream.inner().handle();
        handle.established();
        self.stream
            .connected()
            .proxy(self.to_forwarding_proxy)
            .extra(handle)
    }
}

impl Read for DoorStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: ReadBufCursor<'_>,
    ) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl Write for DoorStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize, std::io::Error>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_flush(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<(), std::io::Error>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<Result<usize, std::io::Error>> {
        Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)
    }
}

/// The door: connects to a destination directly, through the proxy, or not at all.
#[derive(Clone)]
pub struct Door {
    direct: DirectConnector,
    config: Arc<ProxyConfig>,
}

impl Door {
    pub(crate) fn new(config: Arc<ProxyConfig>) -> Self {
        Self::with_limits(config, ConnectionLimits::of_the_process())
    }

    pub(crate) fn with_limits(config: Arc<ProxyConfig>, limits: Arc<ConnectionLimits>) -> Self {
        Self {
            direct: DirectConnector::new(limits),
            config,
        }
    }

    /// A connection that carries bytes to the destination and back: direct, or a tunnel through
    /// the proxy. `dest` has the scheme `http` or `https`, which stands for `ws` and `wss` as
    /// well. For an HTTP proxy it writes out its port unless it is 443.
    pub(crate) fn tunnel(&mut self, dest: Destination) -> Connecting<Socket> {
        let mut direct = self.direct.for_destination(&dest);
        let secure = dest.scheme_str() == Some("https");
        match self.config.route(secure, dest.host().unwrap_or_default()) {
            Route::Direct => direct.call(dest),
            // Either kind of proxy is given the name and looks it up (XP5).
            Route::Proxy(ProxyAddress {
                uri,
                protocol: Protocol::Http { authorization },
            }) => {
                let mut tunnel = Tunnel::new(uri.clone(), direct);
                if let Some(authorization) = authorization {
                    tunnel = tunnel.with_auth(authorization.clone());
                }
                within(
                    self.config.handshake_limit,
                    tunnel
                        .call(dest)
                        .map_err(|error| ConnectionError::ProxyError(Box::new(error))),
                )
            },
            Route::Proxy(ProxyAddress {
                uri,
                protocol: Protocol::Socks5 { credentials },
            }) => {
                let mut socks = SocksV5::new(uri.clone(), direct);
                if let Some(credentials) = credentials {
                    socks = socks.with_auth(credentials.user.clone(), credentials.password.clone());
                }
                within(
                    self.config.handshake_limit,
                    socks.call(with_port(dest)).map_err(|error| {
                        // hyper-util does not export the type of its error, only the words.
                        ConnectionError::ProxyError(
                            if error.to_string() == "SOCKS error: credentials not accepted" {
                                Box::new(Refusal::PasswordRejected)
                            } else {
                                Box::new(error)
                            },
                        )
                    }),
                )
            },
            Route::Refuse(reason) => Box::pin(std::future::ready(Err(
                ConnectionError::ProxyError(Box::new(*reason)),
            ))),
        }
    }
}

/// `tunnel`, which fails when the proxy has not opened it within `limit`. A proxy that accepts the
/// connection and then says nothing would leave the request waiting for ever.
fn within<T: Send + 'static>(
    limit: Duration,
    tunnel: impl Future<Output = Result<T, ConnectionError>> + Send + 'static,
) -> Connecting<T> {
    Box::pin(async move {
        tokio::time::timeout(limit, tunnel)
            .await
            .unwrap_or_else(|_| Err(ConnectionError::ProxyError(Box::new(Refusal::NoAnswer))))
    })
}

/// `dest` with the usual port of its scheme written out, when it names none. hyper-util's
/// `SocksV5` takes 443 for every address without a port.
fn with_port(dest: Destination) -> Destination {
    if dest.port().is_some() || dest.scheme_str() != Some("http") {
        return dest;
    }
    let mut parts = dest.clone().into_parts();
    parts.authority = dest
        .host()
        .and_then(|host| Authority::try_from(format!("{host}:80")).ok());
    Destination::from_parts(parts).unwrap_or(dest)
}

/// For the HTTP connector, which asks a proxy to forward `http:` requests.
impl Service<Destination> for Door {
    type Response = DoorStream;
    type Error = ConnectionError;
    type Future = Connecting<DoorStream>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.direct.poll_ready(cx)
    }

    fn call(&mut self, dest: Destination) -> Self::Future {
        let (connecting, to_forwarding_proxy) = match self.config.forwarding_proxy(&dest) {
            Some(proxy) => {
                let connecting = self
                    .direct
                    .for_destination(&dest)
                    .call(proxy.uri.clone())
                    .map_err(|error| ConnectionError::ProxyError(Box::new(error)));
                (Box::pin(connecting) as Connecting<_>, true)
            },
            None => (self.tunnel(dest), false),
        };
        Box::pin(connecting.map_ok(move |stream| DoorStream {
            stream,
            to_forwarding_proxy,
        }))
    }
}
