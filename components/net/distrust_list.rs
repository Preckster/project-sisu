// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Microsoft's list of distrusted certificates, as Windows keeps it (rule XP14 of
//! `docs/design/proxy.md`). Windows downloads it on its own and stores it in the registry, where
//! every user can read it; nothing here uses the network.
//!
//! The list is a signed certificate trust list (CTL, PKCS #7). It names most certificates by the
//! MD5 hash of their public key (the content of `subjectPublicKey`), and single certificates by the
//! hash of their signed part, made with the hash of their signature.

// The registry and the trust list are read through the system's own functions.
#![expect(unsafe_code)]

use std::collections::HashSet;
use std::ffi::{CStr, c_void};
use std::{io, ptr, slice};

use log::warn;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::Security::Cryptography::{
    CALG_MD5, CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL, CERT_CHAIN_CONTEXT, CERT_CHAIN_DISABLE_AIA,
    CERT_CHAIN_DISABLE_AUTH_ROOT_AUTO_UPDATE, CERT_CHAIN_PARA, CERT_CHAIN_POLICY_MICROSOFT_ROOT,
    CERT_CHAIN_POLICY_PARA, CERT_CHAIN_POLICY_STATUS, CERT_CONTEXT, CERT_STORE_PROV_MSG,
    CERT_TRUST_IS_UNTRUSTED_ROOT, CTL_CONTEXT, CertCloseStore, CertCreateCTLContext,
    CertFreeCTLContext, CertFreeCertificateChain, CertFreeCertificateContext,
    CertGetCertificateChain, CertOpenStore, CertVerifyCertificateChainPolicy, CryptHashCertificate,
    CryptMsgGetAndVerifySigner, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
};
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RegGetValueW,
};

/// Where Windows keeps the list it downloaded, below `HKEY_LOCAL_MACHINE`.
const LIST_KEY: &str = r"SOFTWARE\Microsoft\SystemCertificates\AuthRoot\AutoUpdate";
const LIST_VALUE: &str = "DisallowedCertEncodedCtl";

/// What the list is for (`szOID_DISALLOWED_LIST`).
const DISALLOWED_LIST: &CStr = c"1.3.6.1.4.1.311.10.3.30";
/// How the list names a certificate (`szOID_DISALLOWED_HASH`): by the MD5 hash of its key.
const DISALLOWED_HASH: &CStr = c"1.3.6.1.4.1.311.10.11.15";
/// What the signer of a trust list must be certified for (`szOID_ROOT_LIST_SIGNER`).
const LIST_SIGNER: &CStr = c"1.3.6.1.4.1.311.10.3.9";

/// Under which root the signer of a list must be.
#[derive(Clone, Copy)]
pub enum Signer<'a> {
    /// One of Microsoft's, that this system trusts.
    Microsoft,
    /// This certificate (DER), for tests.
    Root(&'a [u8]),
}

/// The MD5 hash of `data`, as the system computes it.
pub(crate) fn md5(data: &[u8]) -> Option<[u8; 16]> {
    let length = u32::try_from(data.len()).ok()?;
    let mut hash = [0; 16];
    let mut size = 16;
    // SAFETY: `data` holds `length` bytes and `hash` has room for `size` bytes.
    let done = unsafe {
        CryptHashCertificate(
            0,
            CALG_MD5,
            0,
            data.as_ptr(),
            length,
            hash.as_mut_ptr(),
            &mut size,
        )
    };
    (done != 0 && size == 16).then_some(hash)
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The binary value `value` of `key`; `None` if there is none.
pub fn read_value(hive: HKEY, key: &str, value: &str) -> io::Result<Option<Vec<u8>>> {
    let mut size = 0;
    match get_value(hive, key, value, ptr::null_mut(), &mut size) {
        ERROR_SUCCESS => read_value_of_size(hive, key, value, size),
        ERROR_FILE_NOT_FOUND => Ok(None),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}

/// [`read_value`] for a value that was `size` bytes long a moment ago. Windows may have written a
/// longer one since: then it is read again with the length that it has now.
pub fn read_value_of_size(
    hive: HKEY,
    key: &str,
    value: &str,
    mut size: u32,
) -> io::Result<Option<Vec<u8>>> {
    let mut tries = 0;
    loop {
        let mut data = vec![0; size as usize];
        match get_value(hive, key, value, data.as_mut_ptr().cast(), &mut size) {
            ERROR_SUCCESS => {
                data.truncate(size as usize);
                return Ok(Some(data));
            },
            ERROR_MORE_DATA if tries < 4 => tries += 1,
            error => return Err(io::Error::from_raw_os_error(error as i32)),
        }
    }
}

/// `RegGetValueW` for a binary value. `data` is null or holds `size` bytes.
fn get_value(hive: HKEY, key: &str, value: &str, data: *mut c_void, size: &mut u32) -> u32 {
    let (key, value) = (wide(key), wide(value));
    // SAFETY: the names end in zero, and `data` is as the callers above give it.
    unsafe {
        RegGetValueW(
            hive,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_BINARY,
            ptr::null_mut(),
            data,
            size,
        )
    }
}

/// The list that Windows has downloaded; `None` if it has none.
pub fn downloaded_list() -> io::Result<Option<Vec<u8>>> {
    read_value(HKEY_LOCAL_MACHINE, LIST_KEY, LIST_VALUE)
}

struct Ctl(*mut CTL_CONTEXT);

impl Drop for Ctl {
    fn drop(&mut self) {
        // SAFETY: made by `CertCreateCTLContext` and freed once.
        unsafe { CertFreeCTLContext(self.0) };
    }
}

/// What a list names.
#[derive(Debug, Default, PartialEq)]
pub struct Listed {
    /// MD5 hashes of the content of `subjectPublicKey`.
    pub keys: HashSet<[u8; 16]>,
    /// SHA-1 or SHA-2 hashes of the signed part of single certificates.
    pub signed_parts: HashSet<Vec<u8>>,
}

/// The hashes that `list` names, if it is a list of distrusted certificates with a good signature
/// under `signer`.
pub fn listed_hashes(list: &[u8], signer: Signer) -> Result<Listed, &'static str> {
    let length = u32::try_from(list.len()).map_err(|_| "it is too long")?;
    // SAFETY: `list` holds `length` bytes.
    let context = unsafe {
        CertCreateCTLContext(
            X509_ASN_ENCODING | PKCS_7_ASN_ENCODING,
            list.as_ptr(),
            length,
        )
    };
    if context.is_null() {
        return Err("it is not a trust list");
    }
    let context = Ctl(context);
    // SAFETY: the context and what it points to live until `context` is dropped.
    let (ctl, info) = unsafe { (&*context.0, &*(*context.0).pCtlInfo) };
    verify_signature(ctl, info, signer)?;

    // SAFETY: the arrays have the lengths given, and the names end in zero.
    unsafe {
        let usage = slice_of(
            info.SubjectUsage.rgpszUsageIdentifier,
            info.SubjectUsage.cUsageIdentifier,
        );
        if !usage
            .iter()
            .any(|&oid| CStr::from_ptr(oid.cast()) == DISALLOWED_LIST)
        {
            return Err("it is not the list of distrusted certificates");
        }
        if info.SubjectAlgorithm.pszObjId.is_null() ||
            CStr::from_ptr(info.SubjectAlgorithm.pszObjId.cast()) != DISALLOWED_HASH
        {
            return Err("it names certificates in a way that is not known");
        }
        let mut listed = Listed::default();
        for entry in slice_of(info.rgCTLEntry, info.cCTLEntry) {
            let hash = slice_of(
                entry.SubjectIdentifier.pbData,
                entry.SubjectIdentifier.cbData,
            );
            // The length tells which hash it is.
            match hash.len() {
                16 => listed.keys.extend(<[u8; 16]>::try_from(hash)),
                20 | 32 | 48 | 64 => {
                    listed.signed_parts.insert(hash.to_vec());
                },
                // A kind of entry that Microsoft may add: it cannot be matched, and the
                // others count.
                length => warn!(
                    "Skipped an entry of {length} bytes in the list of distrusted certificates"
                ),
            }
        }
        Ok(listed)
    }
}

/// # Safety
///
/// `data` points to `length` values, or `length` is zero.
unsafe fn slice_of<'a, T>(data: *const T, length: u32) -> &'a [T] {
    if length == 0 {
        &[]
    } else {
        // SAFETY: given by the caller.
        unsafe { slice::from_raw_parts(data, length as usize) }
    }
}

/// The signature of the list, and the certificate chain of its signer as it was when the list was
/// made: the certificate that signs a list is valid for a year or so, and an old list stays good.
/// The chain is built without the network.
fn verify_signature(
    ctl: &CTL_CONTEXT,
    info: &windows_sys::Win32::Security::Cryptography::CTL_INFO,
    signer: Signer,
) -> Result<(), &'static str> {
    let mut certificate: *mut CERT_CONTEXT = ptr::null_mut();
    // SAFETY: the message belongs to the context; no further stores are given.
    let verified = unsafe {
        CryptMsgGetAndVerifySigner(
            ctl.hCryptMsg,
            0,
            ptr::null(),
            0,
            &mut certificate,
            ptr::null_mut(),
        )
    };
    if verified == 0 {
        return Err("its signature is not good");
    }
    // SAFETY: the store of the certificates in the message.
    let store = unsafe { CertOpenStore(CERT_STORE_PROV_MSG, 0, 0, 0, ctl.hCryptMsg.cast_const()) };

    let mut usage = [LIST_SIGNER.as_ptr().cast_mut().cast::<u8>()];
    // SAFETY: zero is a valid value of every field.
    let mut parameters: CERT_CHAIN_PARA = unsafe { std::mem::zeroed() };
    parameters.cbSize = size_of::<CERT_CHAIN_PARA>() as u32;
    parameters.RequestedUsage.Usage.cUsageIdentifier = 1;
    parameters.RequestedUsage.Usage.rgpszUsageIdentifier = usage.as_mut_ptr();
    let mut chain: *mut CERT_CHAIN_CONTEXT = ptr::null_mut();
    // SAFETY: all pointers are valid for the call; the flags keep it away from the network.
    let built = unsafe {
        CertGetCertificateChain(
            ptr::null_mut(),
            certificate,
            &info.ThisUpdate,
            store,
            &parameters,
            CERT_CHAIN_CACHE_ONLY_URL_RETRIEVAL |
                CERT_CHAIN_DISABLE_AUTH_ROOT_AUTO_UPDATE |
                CERT_CHAIN_DISABLE_AIA,
            ptr::null(),
            &mut chain,
        )
    };
    let good = built != 0 && chain_is_under(chain, signer);
    // SAFETY: each was made above and is freed once.
    unsafe {
        if !chain.is_null() {
            CertFreeCertificateChain(chain);
        }
        CertCloseStore(store, 0);
        CertFreeCertificateContext(certificate);
    }
    if good {
        Ok(())
    } else {
        Err("its signer is not to be trusted")
    }
}

fn chain_is_under(chain: *const CERT_CHAIN_CONTEXT, signer: Signer) -> bool {
    // SAFETY: a chain that was built, with at least the signer in its first simple chain.
    let (errors, root) = unsafe {
        let chain = &*chain;
        let simple = &**chain.rgpChain;
        let elements = slice_of(simple.rgpElement, simple.cElement);
        let Some(last) = elements.last() else {
            return false;
        };
        let root = &*(**last).pCertContext;
        (
            chain.TrustStatus.dwErrorStatus,
            slice_of(root.pbCertEncoded, root.cbCertEncoded),
        )
    };
    match signer {
        Signer::Root(expected) => errors & !CERT_TRUST_IS_UNTRUSTED_ROOT == 0 && root == expected,
        Signer::Microsoft => {
            if errors != 0 {
                return false;
            }
            // SAFETY: zero is a valid value of every field.
            let (mut parameters, mut status): (CERT_CHAIN_POLICY_PARA, CERT_CHAIN_POLICY_STATUS) =
                unsafe { (std::mem::zeroed(), std::mem::zeroed()) };
            parameters.cbSize = size_of::<CERT_CHAIN_POLICY_PARA>() as u32;
            status.cbSize = size_of::<CERT_CHAIN_POLICY_STATUS>() as u32;
            // SAFETY: all pointers are valid for the call.
            let checked = unsafe {
                CertVerifyCertificateChainPolicy(
                    CERT_CHAIN_POLICY_MICROSOFT_ROOT,
                    chain,
                    &parameters,
                    &mut status,
                )
            };
            checked != 0 && status.dwError == 0
        },
    }
}
