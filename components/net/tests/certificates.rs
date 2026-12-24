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
use std::time::Duration;

use net::connector::{
    CACertificates, CertificateErrorOverrideManager, Distrust, Distrusted, Road, VerifierChoice,
    choose_verifier, create_tls_config, roots_verifier, trusted_roots, verifier_for, verifier_of,
    with_exceptions,
};
use net::door::ProxyConfig;
use net::fetch::methods::FetchContext;
use net_traits::NetworkError;
use net_traits::request::{Referrer, RequestBuilder};
use net_traits::response::Response;
use parking_lot::RwLock;
use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use servo_url::ServoUrl;
use url::Host;

use crate::{fetch_with_context, mock_origin, new_fetch_context, set_proxy};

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

/// Distrust of certificates only, as the stores of a system give it.
fn distrust(certificates: Vec<CertificateDer<'static>>) -> Distrusted {
    Distrusted {
        certificates,
        ..Default::default()
    }
}

// SHA-1, SHA-256, SHA-384 and SHA-512 of the signed part of certificates of the second chain, as
// `openssl asn1parse -strparse 4` cuts it out and `openssl dgst` hashes it.
const D_ROOT_HASHES: [&str; 4] = [
    "82656473034bb34114ed1c1b079e0a54c2495326",
    "b59a2ca1b3febfcd8c26ccb7527cadb11f502e417dc071d1d5165a681b17b371",
    "5c2da7ce5b6b0bb60c6de0b7c1f056f87919d70609a6b2b26192329ae30d37df763ee6b4df8506ddcbce3ef28d1ac07a",
    "4867647f487ffbfb3f80fb9e3985fa39ca95c1b3718f94f01ddc054a368f3837db5ff2a004e3dd604ed775f1637aebab550d420cced60fde5b10e90a027e3d0d",
];
const D_INTERMEDIATE_HASHES: [&str; 4] = [
    "07ad90a8c0747bbed734eb450f9f3f74a16fced7",
    "ff5ec6d0d529f0f5516d62e3b4e20081bd8cdce1f67e0084566802ac3a68ce3f",
    "0b4a9ba8809c1fb93afd1709723662bfad603e4d24a99cb9ea6936a9acc1fdbab3a76f71e58711e773fb347c3bde5048",
    "ae549858dada70530ad2acd40ed9c98fdbd3ff91f25db6179600ceb20c6f807eaa504d73ec0cd6ec49d46e12366c9dffdb60b203a56ac13b2054d6950312b3b7",
];
const D_LEAF_HASHES: [&str; 4] = [
    "8334a603531de21e640184d9d8016543fe118471",
    "24901ee524d78458d14d3080743febda2b2474145a19994123d93e157b73db53",
    "9a1d6613a5fe786cd1a7bfb6f4c45052e4791fadeeef347f75f1d96242df7ce4d1b12c312d53af836c243c9d9185438c",
    "aa699f17c0faf243bc60baae3d0fb82f94083005a4f6c6d27d019ebe4a8688ffa7704cf57f2f6f0d2976a30b414a74b1b94145d2647896bc3d2c4d7815359b54",
];
const D_CROSS_SHA384: &str = "a1bbd185301324725a560e5ca5b59c47340e4eb0de0adfb10a69d745bab37d462501aa4d5213704fd947f4387658725d";

fn bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
        .collect()
}

/// A certificate that the list names by the hash of its signed part is refused, whether the server
/// sent it or it is a root of the system's or the person's; its twin too, and no other.
#[test]
fn test_certificate_with_a_listed_hash_is_refused() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    let listed = |hash: &str| Distrusted {
        signed_parts: [bytes(hash)].into(),
        ..Default::default()
    };
    for (local, added) in [(Some(D_ROOT), None), (None, Some(D_ROOT))] {
        let with = |hash: &str| {
            accepts(roots_verifier(
                local.into_iter().map(certificate).collect(),
                added.into_iter().map(certificate).collect(),
                Some(listed(hash)),
            ))
        };
        // The cross-certificate has the root's name and key, but is another certificate.
        assert!(with(D_CROSS_SHA384), "another certificate is listed");
        for hashes in [D_LEAF_HASHES, D_INTERMEDIATE_HASHES, D_ROOT_HASHES] {
            for hash in hashes {
                assert!(!with(hash), "{hash}");
            }
        }
    }
    let twin = |certificate_of_server: &[u8], intermediate: &[u8], hash: &str| {
        roots_verifier(vec![certificate(D_ROOT)], Vec::new(), Some(listed(hash)))
            .verify_server_cert(
                &certificate(certificate_of_server),
                &[certificate(intermediate)],
                &ServerName::try_from("localhost").unwrap(),
                &[],
                UnixTime::now(),
            )
            .is_ok()
    };
    assert!(twin(D_LEAF_TWIN, D_INTERMEDIATE_TWIN, D_CROSS_SHA384));
    assert!(!twin(D_LEAF_TWIN, D_INTERMEDIATE, D_LEAF_HASHES[2]));
    assert!(!twin(D_LEAF, D_INTERMEDIATE_TWIN, D_INTERMEDIATE_HASHES[2]));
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
    roots_verifier(
        certificates(local),
        certificates(added),
        Some(Distrusted::default()),
    )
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
                Some(distrust(
                    distrusted.iter().map(|pem| certificate(pem)).collect(),
                )),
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
            Some(distrust(
                distrusted.iter().map(|pem| certificate(pem)).collect(),
            )),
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
            Some(distrust(
                distrusted.iter().map(|pem| certificate(pem)).collect(),
            )),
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
    assert!(accepts(verifier(Some(Distrusted::default()))));
    assert!(!accepts(verifier(None)));
}

/// Why `verifier` refuses `leaf` with `intermediates` at `now`: `None` if it accepts it, and
/// `Some(None)` if the reason is not the system's distrust.
fn refusal(
    verifier: &dyn rustls::client::danger::ServerCertVerifier,
    leaf: &[u8],
    intermediates: &[&[u8]],
    now: UnixTime,
) -> Option<Option<Distrust>> {
    let intermediates: Vec<_> = intermediates.iter().map(|pem| certificate(pem)).collect();
    let error = verifier
        .verify_server_cert(
            &certificate(leaf),
            &intermediates,
            &ServerName::try_from("localhost").unwrap(),
            &[],
            now,
        )
        .err()?;
    Some(match error {
        rustls::Error::InvalidCertificate(rustls::CertificateError::Other(other)) => {
            other.0.downcast_ref().copied()
        },
        _ => None,
    })
}

/// The verifier of a connection, with an exception that the person has made for `leaf`.
fn excepted(
    local: &[&[u8]],
    distrusted: Option<Distrusted>,
    leaf: &[u8],
) -> Arc<dyn rustls::client::danger::ServerCertVerifier> {
    let exceptions = CertificateErrorOverrideManager::new();
    exceptions.add_override(&certificate(leaf));
    let local = local.iter().map(|pem| certificate(pem)).collect();
    with_exceptions(
        roots_verifier(local, Vec::new(), distrusted),
        false,
        exceptions,
    )
}

#[test]
fn test_no_exception_lets_a_distrusted_certificate_through() {
    // Installs the crypto provider of the tests.
    let _context = new_fetch_context(None, None, None);
    let with = |pem: &[u8]| Some(distrust(vec![certificate(pem)]));
    let listed = Some(Some(Distrust::Listed));
    // Also when the certificate would be refused for its date as well.
    for now in [
        UnixTime::now(),
        UnixTime::since_unix_epoch(Duration::from_secs(1)),
    ] {
        for distrusted in [D_LEAF, D_INTERMEDIATE, D_ROOT] {
            let verifier = excepted(&[D_ROOT], with(distrusted), D_LEAF);
            assert_eq!(refusal(&*verifier, D_LEAF, &[D_INTERMEDIATE], now), listed);
        }
        // The server's certificate names the distrusted root as its issuer.
        let verifier = excepted(&[ROOT], with(ROOT), LEAF);
        assert_eq!(refusal(&*verifier, LEAF, &[], now), listed);

        let verifier = excepted(&[D_ROOT], None, D_LEAF);
        assert_eq!(
            refusal(&*verifier, D_LEAF, &[D_INTERMEDIATE], now),
            Some(Some(Distrust::Unreadable))
        );

        // With nothing distrusted that the chain is under, the exception holds.
        for distrusted in [Distrusted::default(), distrust(vec![certificate(ROOT)])] {
            let verifier = excepted(&[ROOT], Some(distrusted), D_LEAF);
            assert_eq!(refusal(&*verifier, D_LEAF, &[D_INTERMEDIATE], now), None);
        }
    }
}

#[test]
fn test_distrusted_built_in_root_is_removed() {
    let count = |local: &[&[u8]], distrusted: &[&[u8]]| {
        let certificates =
            |list: &[&[u8]]| list.iter().map(|pem| certificate(pem)).collect::<Vec<_>>();
        trusted_roots(
            certificates(local),
            Vec::new(),
            &distrust(certificates(distrusted)),
        )
        .len()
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
            &distrust(certificates(distrusted)),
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

/// The trust lists of the tests, in the form of Microsoft's. Each is signed by a certificate that
/// expired in 2021, was valid when the list says it was made (June 2020) and is under `list_root`,
/// and names the keys of `D_INTERMEDIATE` and `D_OTHER_ROOT`.
#[cfg(windows)]
mod downloaded_list {
    use std::collections::HashSet;

    use net::connector::{downloaded_hashes, local_distrusted};
    use net::distrust_list::{
        Listed, Signer, downloaded_list, listed_hashes, read_value, read_value_of_size,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_BINARY, RegDeleteTreeW, RegSetKeyValueW,
    };

    use super::*;

    // The MD5 hashes of the keys of the certificates of the second chain and of the built-in root,
    // as `openssl` gives them: MD5 of the content of `subjectPublicKey`.
    const D_ROOT_KEY: u128 = 0x4829617b992638660764a6ce26110012;
    const D_INTERMEDIATE_KEY: u128 = 0x8dd120f117dd9b48f966ba1cb852590b;
    const D_LEAF_KEY: u128 = 0xc5b2c8160d01928ab6ca6dffe220f87b;
    const D_OTHER_ROOT_KEY: u128 = 0x0bf446f7b804f58c0f8bc831c75d2084;
    const BUILT_IN_KEY: u128 = 0x2fe1f70bb05d7c92335bc5e05b984da6;

    /// Distrust of keys only, as the downloaded list gives it.
    fn listed(keys: &[u128]) -> Distrusted {
        Distrusted {
            keys: keys.iter().map(|key| key.to_be_bytes()).collect(),
            ..Default::default()
        }
    }

    /// A key on the list refuses the server's certificate, an intermediate or a root that has it.
    #[test]
    fn test_chain_with_a_listed_key_is_refused() {
        // Installs the crypto provider of the tests.
        let _context = new_fetch_context(None, None, None);
        for (local, added) in [(Some(D_ROOT), None), (None, Some(D_ROOT))] {
            let with = |keys: &[u128]| {
                accepts(roots_verifier(
                    local.into_iter().map(certificate).collect(),
                    added.into_iter().map(certificate).collect(),
                    Some(listed(keys)),
                ))
            };
            assert!(with(&[BUILT_IN_KEY]), "another key is listed");
            assert!(!with(&[D_LEAF_KEY]));
            assert!(!with(&[D_INTERMEDIATE_KEY]));
            assert!(!with(&[D_ROOT_KEY]));
        }
    }

    #[test]
    fn test_page_says_that_the_key_is_listed() {
        const LEAF_KEY: u128 = 0x0cfd0f7165b933d10e2a8802b3650879;
        assert_eq!(
            page_error(&[ROOT], Some(listed(&[LEAF_KEY]))),
            Some(NetworkError::HttpError(DISTRUSTED_PAGE.into()))
        );
    }

    /// Unlike a distrusted certificate that another root issued, a listed key has no way round.
    #[test]
    fn test_cross_certificate_of_a_listed_key_is_refused() {
        // Installs the crypto provider of the tests.
        let _context = new_fetch_context(None, None, None);
        let accepted = |keys: &[u128]| {
            roots_verifier(
                vec![certificate(D_OTHER_ROOT)],
                Vec::new(),
                Some(listed(keys)),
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
        assert!(accepted(&[]));
        assert!(!accepted(&[D_ROOT_KEY]));
        assert!(!accepted(&[D_OTHER_ROOT_KEY]));
    }

    #[test]
    fn test_listed_built_in_root_is_removed() {
        let count = |keys: &[u128]| trusted_roots(Vec::new(), Vec::new(), &listed(keys)).len();
        let built_in = count(&[]);
        assert_eq!(count(&[BUILT_IN_KEY]), built_in - 1);
        assert_eq!(count(&[D_ROOT_KEY]), built_in);
    }

    const LIST: &[u8] = include_bytes!("certificates/list.stl");
    const LIST_ROOT: &[u8] = include_bytes!("certificates/list_root.crt");

    fn expected() -> Listed {
        Listed {
            keys: listed(&[D_INTERMEDIATE_KEY, D_OTHER_ROOT_KEY]).keys,
            signed_parts: [bytes(D_CROSS_SHA384)].into(),
        }
    }

    #[test]
    fn test_list_is_read_under_its_signer() {
        let root = certificate(LIST_ROOT);
        assert_eq!(listed_hashes(LIST, Signer::Root(&root)), Ok(expected()));
    }

    #[test]
    fn test_list_that_is_broken_or_not_signed_as_it_must_be_is_refused() {
        let root = certificate(LIST_ROOT);
        let signer = Signer::Root(&root);
        let problem = |list: &[u8], signer| listed_hashes(list, signer).unwrap_err();

        // The signer is not Microsoft, and not under the root that is asked for.
        assert_eq!(
            problem(LIST, Signer::Microsoft),
            "its signer is not to be trusted"
        );
        for list in [
            include_bytes!("certificates/list_other_signer.stl").as_slice(),
            include_bytes!("certificates/list_signer_not_for_lists.stl"),
        ] {
            assert_eq!(problem(list, signer), "its signer is not to be trusted");
        }
        // One byte of the first entry is changed.
        let mut changed = LIST.to_vec();
        let entry = D_INTERMEDIATE_KEY.to_be_bytes();
        let at = changed.windows(16).position(|w| w == entry).unwrap();
        changed[at] ^= 1;
        assert_eq!(problem(&changed, signer), "its signature is not good");

        assert_eq!(problem(b"not a list", signer), "it is not a trust list");
        assert_eq!(
            problem(&LIST[..LIST.len() / 2], signer),
            "it is not a trust list"
        );
        assert_eq!(
            problem(include_bytes!("certificates/list_other_usage.stl"), signer),
            "it is not the list of distrusted certificates"
        );
        assert_eq!(
            problem(
                include_bytes!("certificates/list_other_algorithm.stl"),
                signer
            ),
            "it names certificates in a way that is not known"
        );
    }

    /// An entry of a length that is not known is left out, and the others count.
    #[test]
    fn test_entry_of_an_unknown_length_is_skipped() {
        let root = certificate(LIST_ROOT);
        assert_eq!(
            listed_hashes(
                include_bytes!("certificates/list_long_entry.stl"),
                Signer::Root(&root)
            ),
            Ok(expected())
        );
    }

    /// A root that the system trusts is not enough: the signer must be under one of Microsoft's.
    /// It changes the machine's store, so it runs only where a check allows that.
    #[test]
    fn test_list_under_an_installed_root_is_not_microsofts() {
        if std::env::var_os("PRECK_TEST_ROOT_INSTALLED").is_none() {
            return;
        }
        let _root = Stored::new(
            schannel::cert_store::CertStore::open_local_machine,
            "Root",
            LIST_ROOT,
        );
        assert_eq!(
            listed_hashes(LIST, Signer::Microsoft),
            Err("its signer is not to be trusted")
        );
    }

    /// A list that is missing distrusts nothing; one that is there and no good refuses all.
    #[test]
    fn test_missing_and_broken_list() {
        let root = certificate(LIST_ROOT);
        let signer = Signer::Root(&root);
        assert_eq!(downloaded_hashes(Ok(None), signer), Some(Listed::default()));
        assert_eq!(
            downloaded_hashes(Ok(Some(LIST.to_vec())), signer),
            Some(expected())
        );
        assert_eq!(downloaded_hashes(Ok(Some(Vec::new())), signer), None);
        assert_eq!(
            downloaded_hashes(Err(std::io::ErrorKind::PermissionDenied.into()), signer),
            None
        );
    }

    /// The list as it comes from the registry. It is written below a key of the user's that is
    /// made for this test; the system's own is not touched.
    #[test]
    fn test_list_from_the_registry_refuses_a_chain() {
        const KEY: &str = r"Software\Preck test of the list of distrusted certificates";
        let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<_>>();
        let (key, value) = (wide(KEY), wide("List"));
        // SAFETY: the names end in zero and the data has the length given.
        let written = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_BINARY,
                LIST.as_ptr().cast(),
                LIST.len() as u32,
            )
        };
        assert_eq!(written, 0);
        let read = read_value(HKEY_CURRENT_USER, KEY, "List");
        let missing = read_value(HKEY_CURRENT_USER, KEY, "Another");
        // As if the value had been shorter when its length was asked for.
        let grown = [0, 1].map(|size| read_value_of_size(HKEY_CURRENT_USER, KEY, "List", size));
        // SAFETY: the name ends in zero.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
        assert_eq!(missing.unwrap(), None);
        for value in grown {
            assert_eq!(value.unwrap().as_deref(), Some(LIST));
        }

        let root = certificate(LIST_ROOT);
        let keys = downloaded_hashes(read, Signer::Root(&root)).unwrap().keys;
        // Installs the crypto provider of the tests.
        let _context = new_fetch_context(None, None, None);
        let with = |keys| {
            accepts(roots_verifier(
                vec![certificate(D_ROOT)],
                Vec::new(),
                Some(Distrusted {
                    keys,
                    ..Default::default()
                }),
            ))
        };
        assert!(with(HashSet::new()));
        assert!(!with(keys));
    }

    /// Microsoft's own list, where this system has downloaded one: its signature is accepted
    /// without the network, and its keys are part of what is distrusted.
    #[test]
    fn test_microsofts_list_of_this_system() {
        let distrusted = local_distrusted().expect("the system's distrust cannot be read");
        match downloaded_list().unwrap() {
            Some(list) => {
                let listed = listed_hashes(&list, Signer::Microsoft).unwrap();
                assert!(!listed.keys.is_empty());
                assert_eq!(distrusted.keys, listed.keys);
                assert_eq!(distrusted.signed_parts, listed.signed_parts);
            },
            None => {
                assert!(distrusted.keys.is_empty());
                assert!(distrusted.signed_parts.is_empty());
            },
        }
    }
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
    let config = manual("127.0.0.1");
    assert!(!config.is_direct());
    let mut context = new_fetch_context(None, None, None);
    let state = Arc::get_mut(&mut context.state).unwrap();
    set_proxy(state, config, ca_certificates);
    fetch_from_server(&mut context)
        .actual_response()
        .status
        .try_code() ==
        Some(http::StatusCode::OK)
}

/// A page from [`server`].
fn fetch_from_server(context: &mut FetchContext) -> Response {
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
    fetch_with_context(request, context)
}

/// What a page from [`server`] fails with under a proxy, with `added` as the person's roots.
fn page_error(added: &[&[u8]], distrusted: Option<Distrusted>) -> Option<NetworkError> {
    let mut context = new_fetch_context(None, None, None);
    let state = Arc::get_mut(&mut context.state).unwrap();
    let added = added.iter().map(|pem| certificate(pem)).collect();
    state.road = RwLock::new(Arc::new(Road::checked_by(
        Arc::new(manual("127.0.0.1")),
        roots_verifier(Vec::new(), added, distrusted),
        state.override_manager.clone(),
    )));
    fetch_from_server(&mut context)
        .actual_response()
        .get_network_error()
        .cloned()
}

const DISTRUSTED_PAGE: &str = "Windows distrusts this certificate, so the page was not loaded.";

/// The page says why in words, and it is not the page that offers an exception.
#[test]
fn test_page_says_that_the_certificate_is_distrusted() {
    assert_eq!(page_error(&[ROOT], Some(Distrusted::default())), None);
    assert_eq!(
        page_error(&[ROOT], Some(distrust(vec![certificate(ROOT)]))),
        Some(NetworkError::HttpError(DISTRUSTED_PAGE.into()))
    );
    assert_eq!(
        page_error(&[ROOT], None),
        Some(NetworkError::HttpError(
            "Windows' list of distrusted certificates could not be used, so nothing is accepted \
             while a proxy is set, and the page was not loaded."
                .into()
        ))
    );
    // Any other bad certificate can still be excepted.
    assert!(matches!(
        page_error(&[], Some(Distrusted::default())),
        Some(NetworkError::SslValidation(..))
    ));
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
