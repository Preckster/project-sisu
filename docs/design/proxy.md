<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Design: proxy settings

- **Status:** a specification. Nothing of it is built
- **Date:** 22 December 2026
- **Issue:** [#539](https://github.com/Preckster/project-sisu/issues/539), part 1
- **Builds on:** [settings](ux/settings.md) (the group "Network" of General is its half of this design) and [own requests](own-requests.md), rules UR2 and UC7

A person can send the browser's traffic through a proxy of their choice. **While a proxy is set, every request and every name lookup of the browser goes through it or does not happen.** There is no Tor mode: the reasons are in the issue and in [the relay note](relay.md), section 4.3. A proxy hides the computer's internet address from sites. It does not make a person anonymous, and no text of the browser says that it does.

## 1. What the browser did when this was written

Measured on a Linux debug build of servoshell from `dev` at commit `6d5e81e60d8`, with GStreamer. [`proxy/measure.py`](proxy/measure.py) is a fake proxy and a second server that stands for "anywhere else"; it runs the browser under `strace` and lists every connection and every name sent to the system's resolver. [Its README](proxy/README.md) says how to run it.

The issue says that the browser has no proxy support at all. **It has some, inherited from Servo, and it leaks.** `Preferences::default` reads `http_proxy`, `https_proxy` and `no_proxy` (or the capital forms) from the environment into three preferences, and `ProxyConnector` in `components/net/connector.rs` uses them. The window sets no preferences of its own for this, so it follows them too.

| # | Question | Found |
| --- | --- | --- |
| M1 | Are `HTTP_PROXY` and the like read? | Yes, both spellings, and `NO_PROXY`. `ALL_PROXY` is not |
| M2 | Does WebSocket use the same connector? | **No.** `websocket_loader.rs` opens its own TCP connection. With a proxy set, a `ws://` connection went directly, and the server's name went to the system's resolver |
| M3 | Who looks up names? | With a proxy: the proxy, for requests of the HTTP connector; the system's resolver for WebSocket (M2), and for every request of a scheme that has no proxy (only `http_proxy` set: the `https:` name was looked up and the request went directly). Without a proxy: the system's resolver |
| M4 | What is an HTTP proxy asked? | `CONNECT` for every request, plain `http:` too. An `http:` address without a port asks for port **443**, because the tunnel takes that as the default |
| M5 | SOCKS? | **None.** A `socks5://` address is accepted and the SOCKS server is sent HTTP `CONNECT` |
| M6 | A proxy address that cannot be read | `socks://…` was ignored **without a word: every request went directly** |
| M7 | An `https://` proxy address | No TLS to the proxy. The `CONNECT` and the password went as clear text |
| M8 | A proxy that is down | The load failed and nothing went directly (requests of the HTTP connector only; M2 and M9 are not covered) |
| M9 | Video and audio | **GStreamer has an HTTP client of its own.** For an HLS playlist that lists other playlists, its `hlsdemux2` fetched the second playlist and the segment itself. With the browser's proxy preference set they went **directly**; with the environment variable it used the variable. Those requests carried no `User-Agent`, and they do not pass the engine's cookies, its request interception or a content blocker, **with or without a proxy** |
| M10 | Is WebRTC in our builds? | Not in the downloads: they are built without GStreamer (`--media-stack dummy`). In a Linux build with GStreamer the code is there and `dom_webrtc_enabled` is off. Turned on, `createOffer` worked, `setLocalDescription` always rejects with `NotSupportedError`, the page's STUN server is never given to GStreamer, and no datagram and no candidate was seen |
| M11 | `preconnect`, `dns-prefetch` | Nothing is connected to or looked up |

Read and not run: WebTransport and HTTP/3 are not in the engine. On Windows the certificate library asks the system to check revocation and lets it fetch over the network, outside the browser's proxy ([own requests](own-requests.md#36-requests-the-system-makes-for-the-browser)). The system's location service sends what its maker says it sends.

## 2. The settings, as the engine sees them

The three preferences `network_http_proxy_uri`, `network_https_proxy_uri` and `network_http_no_proxy` are replaced by one configuration, held by the first process only:

| Value | Meaning |
| --- | --- |
| `Direct` | No proxy |
| `Proxy(kind, host, port, user)` | `kind` is HTTP or SOCKS5. One proxy for all schemes |
| `Refuse(reason)` | A proxy was asked for and cannot be used. Nothing leaves |

and a list of exceptions. They are the preferences `network_proxy_mode` (`none`, `system`, `manual`), `network_proxy_url` and `network_proxy_bypass`. The settings page offers "none", "the system's" and "one you set" ([settings, section 5.1](ux/settings.md#51-general)); each ends in one of the three values.

## 3. Rules

**XP1. One door.** One module of `components/net` opens every connection to another computer and makes every name lookup: the HTTP connector and WebSocket call it, and nothing else in the engine opens a socket. It is the only code that reads the configuration.

**XP2. No fallback.** While the configuration is not `Direct`, a failure of the proxy (not there, refuses, wrong password, broken answer) fails the request. Nothing is tried another way, then or later.

**XP3. What cannot be read is `Refuse`.** An unknown scheme, a missing host, a port out of range, system settings that cannot be read or that need what the browser cannot do: all give `Refuse`, never `Direct`.

**XP4. One proxy for everything.** `http:`, `https:`, `ws:` and `wss:` all use it. There is no setting that leaves one scheme direct.

**XP5. The proxy looks up the names.** With a proxy, the browser never asks the system's resolver for the name of a destination. SOCKS5 is given the name (address type 3), an HTTP proxy gets it in the request line. An address typed as numbers is passed on as numbers. The one lookup the browser makes is of the proxy's own host, when it is written as a name.

**XP6. HTTP and SOCKS5, spoken correctly.** To an HTTP proxy, `http:` is sent in absolute form (`GET http://host/path`), and `https:`, `ws:` and `wss:` through `CONNECT` with the destination's own port (80 or 443 when the address names none). SOCKS5 carries all four. SOCKS4 and TLS to the proxy (`https://` proxy addresses) are not offered and are `Refuse` until they are built.

**XP7. Nothing bypasses the proxy unless the person wrote it.** That includes `localhost` and addresses of the local network. An exception is a host name (which covers the names under it), an address, or a range of addresses. A name is matched as text; it is never looked up to see whether it falls in a range. A listed destination is connected to directly, and its name goes to the system's resolver. `*` is not accepted.

**XP8. `.onion` names never go to the system's resolver.** Without a proxy, a `.onion` address fails at once with its own message. With one, it goes to the proxy, and an exception never matches it.[^rfc7686]

**XP9. The password is kept in memory only.** The address and user name are stored in the settings file; the password is asked for when the proxy first wants it in a run of the browser. It is not given to pages, content processes, the developer tools or the log. A `407` asks for it only when it comes from the proxy itself; a `407` from a site is an ordinary failed request.

**XP10. A change closes the old road first.** When the configuration changes, idle connections are dropped, requests in flight and WebSockets are closed, and media stops, before anything is sent under the new one. No restart.

**XP11. Content processes are not told.** The configuration stays in the first process, as the three preferences do today. A content process may be told one thing: that the connection is not direct (for XP12).

**XP12. WebRTC is off while the connection is not direct.** `new RTCPeerConnection` fails with `NotSupportedError`, whatever `dom_webrtc_enabled` says, so there is no candidate and no datagram. There is no way yet to carry it through a proxy. A later design may allow TURN over TCP through the door.

**XP13. GStreamer does not use the network.** At start, the plugins that open connections by themselves are taken out of its registry: HLS, DASH and Smooth Streaming demuxers (old and new), `soup`, RTSP, RTMP and any like them; the browser then does not say that it can play those types. This holds **with and without a proxy**, because of M9. Media gets its bytes from `servosrc`, which the engine feeds.

**XP14. Certificates are checked without fetching anything.** While the connection is not direct, on Windows and macOS the engine's own verifier is used with the built-in roots and the roots the system holds locally (so a workplace's root still works). No revocation request and no fetch of a missing certificate is made. On Linux nothing changes. The cost: a revoked certificate is not noticed, and a site that sends an incomplete chain fails.

**XP15. The system is not asked where the computer is** while the connection is not direct: the system's location service sends on its own, outside any proxy of ours. A place the person chose is still given to sites they allow.

**XP16. A `file:` address with a host name is refused** while the connection is not direct: on Windows it would make the system connect to that host.

**XP17. The browser's own requests use the same door** (rule UC7 of own requests), and so does anything added later: update checks, list updates, reports.

## 4. Every way out

"Door" means: through XP1, so through the proxy, or refused if there is none to use.

| Way out | Today | With a proxy set |
| --- | --- | --- |
| Pages, frames, scripts, styles, images, fonts, `fetch`, XHR, preflights, redirects | HTTP connector | Door (XP4 to XP6) |
| Downloads, favicons, read-ahead and `prefetch`/`preload`, reports to a page's policy, `sendBeacon`, `EventSource`, workers, background revalidation | HTTP connector | Door |
| WebSocket | **Direct** | Door |
| Name lookup for a destination | System's resolver (direct, WebSocket) | The proxy (XP5) |
| `.onion` | System's resolver | Proxy only (XP8) |
| `preconnect`, `dns-prefetch` | Nothing | Nothing; if built, through the door |
| HLS, DASH and other fetching inside GStreamer | **Direct** | Not possible (XP13) |
| WebRTC | Off, and incomplete | Refused (XP12) |
| WebTransport, HTTP/3 | Not in the engine | Must use the door or be refused |
| Certificate revocation and missing certificates (Windows, macOS) | The system | Not made (XP14) |
| The system's location service | The system | Not asked (XP15) |
| `file://host/…` | The system (Windows) | Refused (XP16) |
| Update and list checks, crash and site reports | Not built | Door (XP17) |
| Developer tools server, WebDriver, the headless program's control port | They listen, or talk to this computer only | Not requests; unchanged |
| Another program that the person opens a file or link with | That program | Outside the browser; the settings sentence says "this browser" |
| The system's own traffic (time, its updates) | The system | Outside the browser |

## 5. The system's settings

| System | Read | Result |
| --- | --- | --- |
| Linux | `http_proxy`, `https_proxy`, `all_proxy`, `no_proxy`, either case. Desktop settings (GNOME, KDE) are **not** read, and the page says so | No proxy variable: direct, and the page says that the system names no proxy. Any variable: each scheme needs its own or `all_proxy`, else that scheme is refused. `http_proxy` serves `http:` and `ws:`, `https_proxy` serves `https:` and `wss:` |
| Windows | The user's proxy settings (`WinHttpGetIEProxyConfigForCurrentUser`), watched for changes | A fixed proxy: used, with the system's exceptions. A setup script or "detect automatically" switched on: `Refuse`, with a message that says which, since the browser runs no script and does no discovery. Neither and no proxy: direct, said on the page |
| macOS | Not shipped. Not offered | |

This is the one place where XP4 and XP7 give way: the system may name a proxy for each scheme and has exceptions of its own. The page shows what was read.

"Detect automatically" is on in many Windows installations where no proxy exists. Those people see the message and choose another setting. That is the safe side: a network that does hand out a proxy this way would otherwise be bypassed without a word.

**Existing behaviour is kept, never made weaker.** A profile that holds no choice is "none", except where the environment names a proxy: there it behaves as "the system's" and the page shows that. Today such a person's requests use the proxy, and an update must not stop that. servoshell and the headless program, which have no settings page, keep reading the environment by the Linux rows above, on every system, and take the preferences of section 2 for scripts and tests.

## 6. What the person sees

A page that fails because of the proxy gets the ordinary error page with one of these (words of [settings, section 12.1](ux/settings.md#121-the-words-of-this-document)): the proxy did not answer, refused the password, or cannot be used. Each says that nothing was sent around the proxy, and offers "Open settings". The browser never offers to "connect without the proxy" from the error page.

## 7. Tests: how we know that nothing leaves directly

A fake proxy only shows what reaches it. A leak is what does **not** reach it, so the proof has to watch the process from outside.

**XT1. The leak test (Linux).** `etc/ci/check_proxy_leaks.py`, grown from `proxy/measure.py`, runs the built browser under `strace -f` (`connect`, `sendto`, `sendmsg`, `sendmmsg`), so libraries are seen too. A page does every row of section 4 that a page can: each element and API, WebSocket, an HLS video with a second playlist, WebRTC, `.onion`, `preconnect`. It runs once with a SOCKS5 proxy and once with an HTTP proxy. **It fails if any process connects or sends to an internet address that is not the proxy's, or if a resolver is asked anything.** Destination names end in `.invalid`, so that only the fake proxy can answer them.

**XT2. The test must be able to fail.** The same page with no proxy must make the detector report direct connections and lookups. Without that, a silent detector looks like a pass.

**XT3. Proxy down.** Nothing but connections to the proxy's address, and the error page's text.

**XT4. Unreadable configuration** (`socks://`, `https://`, an empty host): no connection at all.

**XT5. A change while running:** an open WebSocket and a slow download under one proxy are closed when the configuration changes, and the old proxy gets nothing afterwards.

**XT6. Unit tests** in `components/net` with in-process fake proxies: what each proxy is asked (XP6), the exceptions (XP7), `.onion` (XP8), the password and `407` (XP9), WebSocket, and the browser's own requests once they exist. These run on Linux and Windows.

**XT7. No second door.** The Style check fails if `components/`, `ports/` or `preck/` gain a `TcpStream::connect`, `UdpSocket`, `to_socket_addrs` or `lookup_host` outside the door and a written list of exceptions (listening servers, tests). It cannot see inside dependencies; XT1 is for them.

**Not covered:** XT1 does not run on Windows, which has no `strace`. XP14 to XP16 are tested there by unit tests of which code path is chosen; that Windows itself sends nothing is not observed. A by-hand check with a packet capture on Windows belongs in the release checklist before the Windows window says that it has proxy settings.

## 8. Build issues

Each is one pull request. 1 is a fault of `dev` today and needs none of the others.

| # | Title | What | Needs |
| --- | --- | --- | --- |
| 1 | Media: GStreamer fetches nothing by itself | XP13, with a test that the HLS case of `measure.py` reaches only the engine's requests | |
| 2 | Proxy: one configuration, one door, fail closed | Sections 2 and 5 (environment rows), XP1 to XP5, XP7, XP11; HTTP proxy done right (the HTTP half of XP6); unit tests | |
| 3 | Proxy: WebSocket through the door, and no second door | WebSocket, XT7 | 2 |
| 4 | Proxy: SOCKS5 | The SOCKS5 half of XP6 (hyper-util's `SocksV5`, names not looked up locally) | 2 |
| 5 | Proxy: the leak test | XT1 to XT4 in `build-linux.yml` | 1, 3, 4 |
| 6 | Proxy: refuse what cannot go through it | XP8, XP12, XP15, XP16 | 2 |
| 7 | Proxy: certificates without fetching | XP14 | 2 |
| 8 | Proxy: change without a restart | XP10, XT5 | 3, 4 |
| 9 | Proxy: user name and password | XP9 and the question for the password | 4, 10 |
| 10 | Settings: Network, "none" and "one you set" | The group of [settings](ux/settings.md#51-general) (the user name field comes with 9), its words, the error page of section 6 | 1, 6, 7, 8, and 5 green |
| 11 | Settings: Network, "the system's" | Section 5, the Windows row and the kept behaviour | 10 |

The window offers the setting (10) only when the leak test passes, so that it never promises what it does not hold.

[^rfc7686]: RFC 7686, "The `.onion` Special-Use Domain Name", asks that such names are not looked up in the ordinary DNS.
