// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! WebDriver's cookie commands, run by the constellation.
//!
//! These commands read and set `HttpOnly` cookies (the `HTTP` cookie source) and delete a cookie
//! by name (`DeleteCookie`). A content process may do neither: the first process refuses both
//! (checks 1 and 6 of `docs/design/process-broker.md`). So WebDriver does not ask the script
//! thread of the page, as it did, but the constellation, which is the first process and holds
//! the channels to the network itself (`ResourceThreads`, not the gate of a content process).
//!
//! The constellation does not ask the page for its address. It uses the address that it holds
//! for the pipeline, which the constellation named when it put the page into a process, which
//! the page's own `SetFinalUrl` could change only to an address that the network's answer named
//! (check 16), and which its history changes follow.

use cookie::Cookie;
use embedder_traits::WebDriverCookieCommand;
use hyper_serde::Serde;
use net_traits::CookieSource::{HTTP, NonHTTP};
use net_traits::CoreResourceMsg::{DeleteCookie, DeleteCookies, GetCookiesForUrl, SetCookieForUrl};
use net_traits::ResourceThreads;
use servo_base::generic_channel::{self, GenericSend};
use servo_url::ServoUrl;
use webdriver::error::ErrorStatus;

/// Runs one cookie command of WebDriver against the cookie store of `resource_threads`, for the
/// page at `page`. `None` means that the browsing context has no pipeline (any more). The
/// answer is sent on the command's own channel, and the answers for a missing page are the ones
/// that the script thread gave.
pub(crate) fn run(
    resource_threads: &ResourceThreads,
    page: Option<ServoUrl>,
    command: WebDriverCookieCommand,
) {
    match command {
        WebDriverCookieCommand::GetAll(reply) => {
            reply.send_or_warn(get(resource_threads, page.as_ref(), |_| true));
        },
        WebDriverCookieCommand::Get(name, reply) => {
            reply.send_or_warn(get(resource_threads, page.as_ref(), |cookie| {
                cookie.name() == name
            }));
        },
        WebDriverCookieCommand::Add(cookie, reply) => {
            reply.send_or_warn(add(resource_threads, page, cookie));
        },
        WebDriverCookieCommand::DeleteAll(reply) => {
            // The script thread answered `UnknownError` for a page that is gone.
            let result = match page {
                Some(url) => resource_threads
                    .send(DeleteCookies(Some(url), None))
                    .map_err(|_| ErrorStatus::UnknownError),
                None => Err(ErrorStatus::UnknownError),
            };
            reply.send_or_warn(result);
        },
        WebDriverCookieCommand::Delete(name, reply) => {
            let result = match page {
                Some(url) => resource_threads
                    .send(DeleteCookie(url, name))
                    .map_err(|_| ErrorStatus::UnknownError),
                None => Err(ErrorStatus::UnknownError),
            };
            reply.send_or_warn(result);
        },
    }
}

/// The cookies of the page that a script may see (the `NonHTTP` source, as the script thread
/// asked for them), those for which `wanted` holds. The answer for a page that is gone is no
/// cookies, as it was.
fn get(
    resource_threads: &ResourceThreads,
    page: Option<&ServoUrl>,
    wanted: impl Fn(&Cookie<'static>) -> bool,
) -> Result<Vec<Serde<Cookie<'static>>>, ErrorStatus> {
    let Some(url) = page else {
        return Ok(Vec::new());
    };
    let (sender, receiver) = generic_channel::channel().ok_or(ErrorStatus::UnknownError)?;
    resource_threads
        .send(GetCookiesForUrl(url.clone(), sender, NonHTTP))
        .map_err(|_| ErrorStatus::UnknownError)?;
    let cookies = receiver.recv().map_err(|_| ErrorStatus::UnknownError)?;
    Ok(cookies
        .into_iter()
        .filter(|cookie| wanted(cookie))
        .collect())
}

/// <https://w3c.github.io/webdriver/#add-cookie>, from step 6.
fn add(
    resource_threads: &ResourceThreads,
    page: Option<ServoUrl>,
    cookie: Cookie<'static>,
) -> Result<(), ErrorStatus> {
    let Some(url) = page else {
        return Err(ErrorStatus::NoSuchWindow);
    };
    // The cookie-averse documents: a page that is not at an address of the network.
    // <https://html.spec.whatwg.org/multipage/#cookie-averse-document-object>
    if !matches!(url.scheme(), "ftp" | "http" | "https") {
        return Err(ErrorStatus::InvalidCookieDomain);
    }
    // A cookie whose domain is not the page's host is for another site.
    if let Some(domain) = cookie.domain() &&
        url.host_str() != Some(domain)
    {
        return Err(ErrorStatus::InvalidCookieDomain);
    }
    // WebDriver is the one that sets `HttpOnly` cookies, with the source that only the first
    // process may use.
    let source = if cookie.http_only().unwrap_or(false) {
        HTTP
    } else {
        NonHTTP
    };
    resource_threads
        .send(SetCookieForUrl(url, Serde(cookie), source, None))
        .map_err(|_| ErrorStatus::UnknownError)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::thread;

    use net_traits::CoreResourceMsg;

    use super::*;

    /// What the stand-in for the network's resource thread was asked.
    #[derive(Debug, PartialEq)]
    enum Asked {
        Get(String, net_traits::CookieSource),
        Set(String, String, net_traits::CookieSource),
        Delete(String, String),
        DeleteAll(String),
    }

    /// A stand-in for the network's resource thread, which keeps a note of what the cookie
    /// messages asked and answers a read with the cookies `a=1` and `b=2`.
    fn network() -> (ResourceThreads, Arc<Mutex<Vec<Asked>>>) {
        #[cfg(feature = "multiprocess")]
        crate::event_loop::tests::ipc();
        let (sender, receiver) = generic_channel::channel::<CoreResourceMsg>().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        thread::spawn(move || {
            while let Ok(message) = receiver.recv() {
                let mut seen = seen.lock().unwrap();
                match message {
                    GetCookiesForUrl(url, reply, source) => {
                        seen.push(Asked::Get(url.to_string(), source));
                        let cookies = ["a=1", "b=2"]
                            .map(|text| Serde(Cookie::parse(text).unwrap().into_owned()))
                            .to_vec();
                        let _ = reply.send(cookies);
                    },
                    SetCookieForUrl(url, cookie, source, _) => {
                        seen.push(Asked::Set(
                            url.to_string(),
                            cookie.name().to_owned(),
                            source,
                        ));
                    },
                    DeleteCookie(url, name) => seen.push(Asked::Delete(url.to_string(), name)),
                    DeleteCookies(Some(url), _) => seen.push(Asked::DeleteAll(url.to_string())),
                    other => panic!("unexpected message {other:?}"),
                }
            }
        });
        (ResourceThreads::new(sender), asked)
    }

    fn page() -> Option<ServoUrl> {
        Some(ServoUrl::parse("http://site.example/path").unwrap())
    }

    fn run_and_wait<T: serde::Serialize + for<'de> serde::Deserialize<'de>>(
        threads: &ResourceThreads,
        page: Option<ServoUrl>,
        make: impl FnOnce(generic_channel::GenericSender<T>) -> WebDriverCookieCommand,
    ) -> T {
        let (sender, receiver) = generic_channel::channel().unwrap();
        run(threads, page, make(sender));
        receiver.recv().unwrap()
    }

    /// Messages to the network thread are read in the order that they were sent in, so a read
    /// that has been answered shows what came before it.
    fn names(threads: &ResourceThreads) -> Vec<String> {
        run_and_wait(threads, page(), WebDriverCookieCommand::GetAll)
            .unwrap()
            .iter()
            .map(|cookie| cookie.name().to_owned())
            .collect()
    }

    #[test]
    fn get_all_reads_the_cookies_of_the_page_as_a_script_does() {
        let (threads, asked) = network();
        assert_eq!(names(&threads), ["a", "b"]);
        assert_eq!(
            *asked.lock().unwrap(),
            [Asked::Get(
                "http://site.example/path".into(),
                net_traits::CookieSource::NonHTTP
            )]
        );
    }

    #[test]
    fn get_by_name_keeps_the_cookies_of_that_name() {
        let (threads, _) = network();
        let cookies = run_and_wait(&threads, page(), |reply| {
            WebDriverCookieCommand::Get("b".into(), reply)
        })
        .unwrap();
        assert_eq!(cookies.len(), 1);
        assert_eq!(cookies[0].value(), "2");
        let none = run_and_wait(&threads, page(), |reply| {
            WebDriverCookieCommand::Get("c".into(), reply)
        })
        .unwrap();
        assert!(none.is_empty());
    }

    #[test]
    fn reads_of_a_page_that_is_gone_give_no_cookies() {
        let (threads, asked) = network();
        let all = run_and_wait(&threads, None, WebDriverCookieCommand::GetAll).unwrap();
        assert!(all.is_empty());
        assert!(asked.lock().unwrap().is_empty());
    }

    #[test]
    fn an_httponly_cookie_is_set_with_the_http_source_and_another_as_a_script_does() {
        let (threads, asked) = network();
        for text in ["session=1; HttpOnly", "plain=1"] {
            let cookie = Cookie::parse(text).unwrap().into_owned();
            let result = run_and_wait(&threads, page(), |reply| {
                WebDriverCookieCommand::Add(cookie, reply)
            });
            assert_eq!(result, Ok(()));
        }
        names(&threads);
        let asked = asked.lock().unwrap();
        assert_eq!(
            asked[..2],
            [
                Asked::Set(
                    "http://site.example/path".into(),
                    "session".into(),
                    net_traits::CookieSource::HTTP
                ),
                Asked::Set(
                    "http://site.example/path".into(),
                    "plain".into(),
                    net_traits::CookieSource::NonHTTP
                ),
            ]
        );
    }

    #[test]
    fn a_cookie_of_another_domain_or_for_a_page_without_cookies_is_refused() {
        let (threads, asked) = network();
        let add = |page: Option<ServoUrl>, text: &str| {
            let cookie = Cookie::parse(text.to_owned()).unwrap().into_owned();
            run_and_wait(&threads, page, |reply| {
                WebDriverCookieCommand::Add(cookie, reply)
            })
        };
        // Its domain is not the host of the page.
        assert_eq!(
            add(page(), "a=1; Domain=other.example"),
            Err(ErrorStatus::InvalidCookieDomain)
        );
        // Its domain is the host of the page.
        assert_eq!(add(page(), "a=1; Domain=site.example"), Ok(()));
        // A cookie-averse document: the page is not at an address of the network.
        for url in ["about:blank", "data:text/html,x", "file:///tmp/a.html"] {
            assert_eq!(
                add(Some(ServoUrl::parse(url).unwrap()), "a=1"),
                Err(ErrorStatus::InvalidCookieDomain),
                "{url}"
            );
        }
        // The page is gone.
        assert_eq!(add(None, "a=1"), Err(ErrorStatus::NoSuchWindow));
        names(&threads);
        // Only the one that was allowed reached the network, and it was the first thing that did.
        assert_eq!(asked.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_cookie_is_deleted_by_name_and_all_of_a_page_are_deleted() {
        let (threads, asked) = network();
        assert_eq!(
            run_and_wait(&threads, page(), |reply| WebDriverCookieCommand::Delete(
                "a".into(),
                reply
            )),
            Ok(())
        );
        assert_eq!(
            run_and_wait(&threads, page(), WebDriverCookieCommand::DeleteAll),
            Ok(())
        );
        names(&threads);
        assert_eq!(
            asked.lock().unwrap()[..2],
            [
                Asked::Delete("http://site.example/path".into(), "a".into()),
                Asked::DeleteAll("http://site.example/path".into()),
            ]
        );
        // A page that is gone: an error, and nothing deleted.
        assert_eq!(
            run_and_wait(&threads, None, WebDriverCookieCommand::DeleteAll),
            Err(ErrorStatus::UnknownError)
        );
        assert_eq!(
            run_and_wait(&threads, None, |reply| WebDriverCookieCommand::Delete(
                "a".into(),
                reply
            )),
            Err(ErrorStatus::UnknownError)
        );
        assert_eq!(asked.lock().unwrap().len(), 3);
    }
}
