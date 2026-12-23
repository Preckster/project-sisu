// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Rule XP14 of `docs/design/proxy.md`: while the connection is not direct, certificates are
//! checked by a verifier that fetches nothing, and a root that was installed on the system still
//! works.
//!
//! The certificates under `certificates/` were made for these tests. The keys of their roots and
//! intermediates do not exist any more. `root.crt` is installed by the Windows check for the time
//! of the unit tests, which then sets `PRECK_TEST_ROOT_INSTALLED`. With that variable, one test
//! also changes the machine's and the user's certificate stores itself and puts them back.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use net::connector::{
    CACertificates, CertificateErrorOverrideManager, VerifierChoice, choose_verifier,
    create_http_client, create_tls_config, roots_verifier, trusted_roots, verifier_for,
    verifier_of,
};
use net::door::ProxyConfig;
use net_traits::request::{Referrer, RequestBuilder};
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use servo_url::ServoUrl;
use url::Host;

use crate::{fetch_with_context, mock_origin, new_fetch_context};

const ROOT: &[u8] = include_bytes!("certificates/root.crt");
const INTERMEDIATE: &[u8] = include_bytes!("certificates/intermediate.crt");
const LEAF: &[u8] = include_bytes!("certificates/leaf.crt");
const LEAF_OF_INTERMEDIATE: &[u8] = include_bytes!("certificates/leaf_of_intermediate.crt");
const KEY: &[u8] = include_bytes!("certificates/leaf.key");

// A second chain, for the tests of distrust: nothing else uses it.
const D_ROOT: &[u8] = include_bytes!("certificates/distrust_root.crt");
const D_INTERMEDIATE: &[u8] = include_bytes!("certificates/distrust_intermediate.crt");
const D_LEAF: &[u8] = include_bytes!("certificates/distrust_leaf.crt");
/// The name and key of `D_ROOT` in a certificate that another root issued.
const D_CROSS: &[u8] = include_bytes!("certificates/distrust_cross.crt");
/// The root that issued `D_CROSS`.
const D_OTHER_ROOT: &[u8] = include_bytes!("certificates/distrust_other_root.crt");
/// The twins of three of these: the same signed part, and the ECDSA signature `(r, n - s)`
/// instead of `(r, s)`, which is as valid. Anybody can make one without a key.
const D_INTERMEDIATE_TWIN: &[u8] = include_bytes!("certificates/distrust_intermediate_twin.crt");
const D_LEAF_TWIN: &[u8] = include_bytes!("certificates/distrust_leaf_twin.crt");
const D_CROSS_TWIN: &[u8] = include_bytes!("certificates/distrust_cross_twin.crt");
/// A root that is built in, as a certificate: ISRG Root X1.
const BUILT_IN: &[u8] = include_bytes!("certificates/isrg_root_x1.crt");

fn certificate(pem: &[u8]) -> CertificateDer<'static> {
    CertificateDer::from_pem_slice(pem).unwrap()
}

fn manual(bypass: &str) -> ProxyConfig {
    ProxyConfig::new("manual", "http://127.0.0.1:1", bypass, |_| None)
}

#[test]
fn test_choice_of_the_verifier() {
    use VerifierChoice::*;
    for (direct, system_may_fetch, built_in_only, choice) in [
        (true, true, false, Platform),
        (true, false, false, Platform),
        (false, false, false, Platform),
        (false, true, false, BuiltInAndLocalRoots),
        (true, true, true, BuiltInRoots),
        (true, false, true, BuiltInRoots),
        (false, false, true, BuiltInRoots),
        (false, true, true, BuiltInAndLocalRoots),
    ] {
        assert_eq!(
            choose_verifier(direct, system_may_fetch, built_in_only),
            choice,
            "direct {direct}, system may fetch {system_may_fetch}, built in {built_in_only}"
        );
    }
}

#[test]
fn test_verifier_of_each_proxy_configuration() {
    let not_direct = if cfg!(any(windows, target_os = "macos")) {
        VerifierChoice::BuiltInAndLocalRoots
    } else {
        VerifierChoice::Platform
    };
    let no_variables = ProxyConfig::new("system", "", "", |_| None);
    for direct in [ProxyConfig::direct(), no_variables] {
        assert!(direct.is_direct());
        assert_eq!(verifier_for(&direct), VerifierChoice::Platform);
    }
    // A proxy for one pair of schemes only, a proxy with an exception, and nothing at all.
    let one_scheme = ProxyConfig::new("system", "", "", |name| {
        (name == "http_proxy").then(|| "http://127.0.0.1:1".into())
    });
    let refused = ProxyConfig::new("refuse", "", "", |_| None);
    for config in [manual(""), manual("example.org"), one_scheme, refused] {
        assert!(!config.is_direct());
        assert_eq!(verifier_for(&config), not_direct, "{config:?}");
    }
}

#[test]
fn test_verifier_that_is_built_for_each_choice() {
    let built = |choice| format!("{:?}", verifier_of(choice, CACertificates::Default));
    assert!(!built(VerifierChoice::Platform).starts_with("RootsVerifier"));
    for choice in [
        VerifierChoice::BuiltInRoots,
        VerifierChoice::BuiltInAndLocalRoots,
    ] {
        assert!(built(choice).starts_with("RootsVerifier"), "{choice:?}");
    }
}

/// The configuration that connections are made with holds the verifier of its proxy.
#[test]
fn test_tls_config_takes_the_verifier_of_its_proxy() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    for config in [ProxyConfig::direct(), manual("")] {
        let tls_config = create_tls_config(
            CACertificates::Default,
            false,
            CertificateErrorOverrideManager::new(),
            &config,
        );
        assert_eq!(
            format!("{tls_config:?}").contains("main_verifier: RootsVerifier"),
            verifier_for(&config) != VerifierChoice::Platform,
            "{config:?}"
        );
    }
}

fn check(
    local: &[&[u8]],
    added: &[&[u8]],
    leaf: &[u8],
    intermediates: &[&[u8]],
    name: &str,
) -> bool {
    let certificates = |list: &[&[u8]]| list.iter().map(|pem| certificate(pem)).collect::<Vec<_>>();
    roots_verifier(certificates(local), certificates(added), Some(Vec::new()))
        .verify_server_cert(
            &certificate(leaf),
            &certificates(intermediates),
            &ServerName::try_from(name).unwrap(),
            &[],
            UnixTime::now(),
        )
        .is_ok()
}

#[test]
fn test_installed_and_added_roots_are_trusted() {
    for name in ["localhost", "127.0.0.1"] {
        assert!(check(&[ROOT], &[], LEAF, &[], name), "local, {name}");
        assert!(check(&[], &[ROOT], LEAF, &[], name), "added, {name}");
        assert!(!check(&[], &[], LEAF, &[], name), "neither, {name}");
    }
    assert!(!check(&[ROOT], &[], LEAF, &[], "other.invalid"));
}

/// The cost that XP14 names: a certificate that the server left out is not looked for.
#[test]
fn test_incomplete_chain_fails() {
    assert!(check(
        &[ROOT],
        &[],
        LEAF_OF_INTERMEDIATE,
        &[INTERMEDIATE],
        "localhost"
    ));
    assert!(!check(&[ROOT], &[], LEAF_OF_INTERMEDIATE, &[], "localhost"));
}

/// Whether `D_LEAF` with `D_INTERMEDIATE` is accepted by `verifier`.
fn accepts(verifier: Arc<dyn rustls::client::danger::ServerCertVerifier>) -> bool {
    verifier
        .verify_server_cert(
            &certificate(D_LEAF),
            &[certificate(D_INTERMEDIATE)],
            &ServerName::try_from("localhost").unwrap(),
            &[],
            UnixTime::now(),
        )
        .is_ok()
}

#[test]
fn test_chain_with_a_distrusted_certificate_is_refused() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    // The root comes from the system's store or from the person.
    for (local, added) in [(Some(D_ROOT), None), (None, Some(D_ROOT))] {
        let with = |distrusted: &[&[u8]]| {
            accepts(roots_verifier(
                local.into_iter().map(certificate).collect(),
                added.into_iter().map(certificate).collect(),
                Some(distrusted.iter().map(|pem| certificate(pem)).collect()),
            ))
        };
        assert!(with(&[]));
        assert!(with(&[LEAF]), "another certificate is distrusted");
        assert!(!with(&[D_LEAF]));
        assert!(!with(&[D_INTERMEDIATE]));
        assert!(!with(&[D_ROOT]));
        // A cross-certificate of the root distrusts that path, not the root itself.
        assert!(with(&[D_CROSS]));
    }
}

/// A distrusted certificate stays distrusted when the bytes outside its signed part are changed.
#[test]
fn test_twin_of_a_distrusted_certificate_is_refused() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    let accepted = |distrusted: &[&[u8]], leaf: &[u8], intermediate: &[u8]| {
        roots_verifier(
            vec![certificate(D_ROOT)],
            Vec::new(),
            Some(distrusted.iter().map(|pem| certificate(pem)).collect()),
        )
        .verify_server_cert(
            &certificate(leaf),
            &[certificate(intermediate)],
            &ServerName::try_from("localhost").unwrap(),
            &[],
            UnixTime::now(),
        )
        .is_ok()
    };
    for (twin, original) in [(D_LEAF_TWIN, D_LEAF), (D_INTERMEDIATE_TWIN, D_INTERMEDIATE)] {
        assert_ne!(certificate(twin), certificate(original));
    }
    // The twins are valid certificates.
    assert!(accepted(&[], D_LEAF_TWIN, D_INTERMEDIATE));
    assert!(accepted(&[], D_LEAF, D_INTERMEDIATE_TWIN));
    assert!(!accepted(&[D_LEAF], D_LEAF_TWIN, D_INTERMEDIATE));
    assert!(!accepted(&[D_INTERMEDIATE], D_LEAF, D_INTERMEDIATE_TWIN));
}

/// A distrusted root stays distrusted where another root has certified its name and key.
#[test]
fn test_cross_certificate_of_a_distrusted_root_is_refused() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    let accepted = |local: &[&[u8]], distrusted: &[&[u8]]| {
        roots_verifier(
            local.iter().map(|pem| certificate(pem)).collect(),
            Vec::new(),
            Some(distrusted.iter().map(|pem| certificate(pem)).collect()),
        )
        .verify_server_cert(
            &certificate(D_LEAF),
            &[certificate(D_INTERMEDIATE), certificate(D_CROSS)],
            &ServerName::try_from("localhost").unwrap(),
            &[],
            UnixTime::now(),
        )
        .is_ok()
    };
    // The path through the other root works.
    assert!(accepted(&[D_OTHER_ROOT], &[]));
    assert!(!accepted(&[D_OTHER_ROOT], &[D_ROOT]));
    assert!(!accepted(&[D_ROOT, D_OTHER_ROOT], &[D_ROOT]));
    // A distrusted cross-certificate cuts its own path only.
    assert!(!accepted(&[D_OTHER_ROOT], &[D_CROSS]));
    assert!(accepted(&[D_ROOT, D_OTHER_ROOT], &[D_CROSS]));
}

/// What cannot be read is refused (XP3): without the list, not even a good chain is accepted.
#[test]
fn test_nothing_is_accepted_without_the_distrusted_list() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    let verifier = |distrusted| roots_verifier(vec![certificate(D_ROOT)], Vec::new(), distrusted);
    assert!(accepts(verifier(Some(Vec::new()))));
    assert!(!accepts(verifier(None)));
}

#[test]
fn test_distrusted_built_in_root_is_removed() {
    let count = |local: &[&[u8]], distrusted: &[&[u8]]| {
        let certificates =
            |list: &[&[u8]]| list.iter().map(|pem| certificate(pem)).collect::<Vec<_>>();
        trusted_roots(certificates(local), Vec::new(), &certificates(distrusted)).len()
    };
    let built_in = count(&[], &[]);
    assert_eq!(count(&[], &[BUILT_IN]), built_in - 1);
    // Also when the system's store holds it too.
    assert_eq!(count(&[BUILT_IN], &[BUILT_IN]), built_in - 1);
    // A distrusted certificate that is not built in takes nothing away.
    assert_eq!(count(&[], &[D_ROOT]), built_in);
}

/// A certificate that does not name itself as its issuer, in the system's or the person's roots
/// and distrusted at the same time: it is not matched by name and key, so it must be left out as
/// a certificate.
#[test]
fn test_distrusted_certificate_is_not_taken_as_a_root() {
    let count = |local: &[&[u8]], added: &[&[u8]], distrusted: &[&[u8]]| {
        let certificates =
            |list: &[&[u8]]| list.iter().map(|pem| certificate(pem)).collect::<Vec<_>>();
        trusted_roots(
            certificates(local),
            certificates(added),
            &certificates(distrusted),
        )
        .len()
    };
    let built_in = count(&[], &[], &[]);
    assert_eq!(count(&[D_CROSS], &[], &[]), built_in + 1);
    assert_eq!(count(&[], &[D_CROSS], &[]), built_in + 1);
    assert_eq!(count(&[D_CROSS], &[], &[D_CROSS]), built_in);
    assert_eq!(count(&[], &[D_CROSS], &[D_CROSS]), built_in);
    // Its twin is the same certificate.
    assert_eq!(count(&[D_CROSS_TWIN], &[], &[D_CROSS]), built_in);
    assert_eq!(count(&[], &[D_CROSS_TWIN], &[D_CROSS]), built_in);
}

/// A certificate that is in one of the system's stores until this is dropped.
#[cfg(windows)]
struct Stored {
    open: fn(&str) -> std::io::Result<schannel::cert_store::CertStore>,
    name: &'static str,
    certificate: CertificateDer<'static>,
}

#[cfg(windows)]
impl Stored {
    fn new(
        open: fn(&str) -> std::io::Result<schannel::cert_store::CertStore>,
        name: &'static str,
        pem: &[u8],
    ) -> Self {
        let certificate = certificate(pem);
        let context = schannel::cert_context::CertContext::new(&certificate).unwrap();
        open(name)
            .unwrap()
            .add_cert(&context, schannel::cert_store::CertAdd::ReplaceExisting)
            .unwrap();
        Stored {
            open,
            name,
            certificate,
        }
    }
}

#[cfg(windows)]
impl Drop for Stored {
    fn drop(&mut self) {
        // Deleting the context that adding returned reports success and removes nothing, so the
        // certificate is found in the store opened anew.
        let store = (self.open)(self.name).unwrap();
        let stored = store
            .certs()
            .find(|stored| stored.to_der() == self.certificate.as_ref());
        stored.unwrap().delete().unwrap();
    }
}

/// The stores themselves. It changes them, so it runs only where a check allows that.
#[cfg(windows)]
#[test]
fn test_certificate_in_the_disallowed_store_is_refused() {
    use schannel::cert_store::CertStore;

    if std::env::var_os("PRECK_TEST_ROOT_INSTALLED").is_none() {
        return;
    }
    let _context = new_fetch_context(None, None, None);
    // An empty list of added certificates makes a verifier that reads the stores anew.
    let accepted = || {
        accepts(verifier_of(
            VerifierChoice::BuiltInAndLocalRoots,
            CACertificates::Override(Vec::new()),
        ))
    };
    let _root = Stored::new(CertStore::open_local_machine, "Root", D_ROOT);
    // The verifier that connections without added certificates share reads the stores once in a
    // process, and each test has its own, so it reads them here.
    let distrusted = Stored::new(CertStore::open_local_machine, "Disallowed", D_INTERMEDIATE);
    assert!(!accepts(verifier_of(
        VerifierChoice::BuiltInAndLocalRoots,
        CACertificates::Default,
    )));
    drop(distrusted);
    assert!(accepted());
    for open in [CertStore::open_local_machine, CertStore::open_current_user] {
        let distrusted = Stored::new(open, "Disallowed", D_INTERMEDIATE);
        assert!(!accepted());
        drop(distrusted);
        assert!(accepted());
    }
    // In `ROOT` and `Disallowed` at once.
    let distrusted = Stored::new(CertStore::open_local_machine, "Disallowed", D_ROOT);
    assert!(!accepted());
    drop(distrusted);
    assert!(accepted());
}

/// Answers one `https:` request on this computer with the certificate of the test root.
fn server() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let config = Arc::new(
        rustls::ServerConfig::builder()
            .with_no_client_auth()
            .with_single_cert(
                vec![certificate(LEAF)],
                PrivateKeyDer::from_pem_slice(KEY).unwrap(),
            )
            .unwrap(),
    );
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut connection = rustls::ServerConnection::new(config).unwrap();
        let mut stream = rustls::Stream::new(&mut connection, &mut socket);
        let mut request = [0; 4096];
        // A client that refuses the certificate makes the read fail.
        if stream.read(&mut request).is_ok() {
            let _ = stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            let _ = stream.flush();
        }
    });
    port
}

/// Whether a page loads from [`server`] under a proxy configuration that the server's address is
/// an exception of: not direct, and still nothing but this computer is talked to.
fn loads(ca_certificates: CACertificates<'static>) -> bool {
    let config = Arc::new(manual("127.0.0.1"));
    assert!(!config.is_direct());
    let mut context = new_fetch_context(None, None, None);
    let state = Arc::get_mut(&mut context.state).unwrap();
    state.client = create_http_client(
        create_tls_config(
            ca_certificates,
            false,
            state.override_manager.clone(),
            &config,
        ),
        config.clone(),
    );
    state.proxy = config;

    let url = ServoUrl::parse(&format!("https://127.0.0.1:{}/", server())).unwrap();
    assert!(matches!(url.host(), Some(Host::Ipv4(_))));
    let request = RequestBuilder::new(
        None,
        net_traits::blob_url_store::UrlWithBlobClaim::from_url_without_having_claimed_blob(url),
        Referrer::NoReferrer,
    )
    .origin(mock_origin())
    .policy_container(Default::default())
    .build();
    // The response to another origin is opaque, so its status is in the response inside. A
    // refused certificate is a network error, which has no status.
    let response = fetch_with_context(request, &mut context);
    response.actual_response().status.try_code() == Some(http::StatusCode::OK)
}

#[test]
fn test_page_loads_under_a_proxy_with_an_added_root() {
    assert!(loads(CACertificates::Override(vec![certificate(ROOT)])));
}

#[test]
fn test_page_loads_under_a_proxy_with_an_installed_root() {
    if std::env::var_os("PRECK_TEST_ROOT_INSTALLED").is_none() {
        return;
    }
    assert!(net::connector::local_roots().contains(&certificate(ROOT)));
    assert!(loads(CACertificates::Default));
}
