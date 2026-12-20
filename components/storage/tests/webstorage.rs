/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use profile::mem as profile_mem;
use servo_base::generic_channel as base_channel;
use servo_base::generic_channel::GenericSend;
use servo_base::id::TEST_WEBVIEW_ID;
use servo_default_resources as _;
use servo_url::{ImmutableOrigin, ServoUrl};
use storage::DataDirectory;
use storage_traits::StorageThreads;
use storage_traits::webstorage_thread::{WebStorageThreadMsg, WebStorageType};

pub(crate) struct WebStorageTest {
    data_directory: Option<DataDirectory>,
    private_data_directory: Option<DataDirectory>,
    threads: StorageThreads,
    private: bool,
}

impl WebStorageTest {
    pub(crate) fn create_threads() -> (
        DataDirectory,
        DataDirectory,
        (StorageThreads, StorageThreads),
    ) {
        let mem_profiler_chan = profile_mem::Profiler::create();
        let data_directory = DataDirectory::temporary_with_fallback(None);
        let private_data_directory = DataDirectory::temporary_with_fallback(None);
        let threads = storage::new_storage_threads(
            mem_profiler_chan,
            &data_directory,
            &private_data_directory,
        );
        (data_directory, private_data_directory, threads)
    }

    pub(crate) fn new() -> Self {
        let (data_directory, private_data_directory, threads) = Self::create_threads();
        Self {
            data_directory: Some(data_directory),
            private_data_directory: Some(private_data_directory),
            threads: threads.1,
            private: false,
        }
    }

    fn new_private() -> Self {
        let (data_directory, private_data_directory, threads) = Self::create_threads();
        Self {
            data_directory: Some(data_directory),
            private_data_directory: Some(private_data_directory),
            threads: threads.0,
            private: true,
        }
    }

    pub(crate) fn restart(mut self) -> Self {
        let data_directory = self.data_directory.take().unwrap();
        let private_data_directory = self.private_data_directory.take().unwrap();
        let mem_profiler_chan = profile_mem::Profiler::create();
        let threads = storage::new_storage_threads(
            mem_profiler_chan,
            &data_directory,
            &private_data_directory,
        );

        Self {
            data_directory: Some(data_directory),
            private_data_directory: Some(private_data_directory),
            threads: if self.private { threads.0 } else { threads.1 },
            private: self.private,
        }
    }

    pub(crate) fn threads(&self) -> StorageThreads {
        self.threads.clone()
    }

    pub(crate) fn length(&self, storage_type: WebStorageType, origin: &ImmutableOrigin) -> usize {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Length(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn key(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        index: u32,
    ) -> Option<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Key(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                index,
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn keys(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
    ) -> Vec<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Keys(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn get_item(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        key: &str,
    ) -> Option<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::GetItem(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                key.into(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn set_item(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        key: &str,
        value: &str,
    ) -> Result<(bool, Option<String>), ()> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::SetItem(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                key.into(),
                value.into(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn remove_item(
        &self,
        storage_type: WebStorageType,
        origin: &ImmutableOrigin,
        key: &str,
    ) -> Option<String> {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::RemoveItem(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
                key.into(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    pub(crate) fn clear(&self, storage_type: WebStorageType, origin: &ImmutableOrigin) -> bool {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Clear(
                sender,
                storage_type,
                TEST_WEBVIEW_ID,
                origin.clone(),
            ))
            .unwrap();
        receiver.recv().unwrap()
    }

    /// Gracefully shut down the webstorage thread to avoid dangling threads in tests.
    fn shutdown(&self) {
        let (sender, receiver) = base_channel::channel().unwrap();
        self.threads
            .send(WebStorageThreadMsg::Exit(sender))
            .expect("failed to send Exit");
        // Wait for acknowledgement so the thread terminates before the test ends.
        let _ = receiver.recv();
    }
}

impl Drop for WebStorageTest {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[test]
fn set_and_get_item() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let result = test.set_item(WebStorageType::Local, &url.origin(), "foo", "bar");
    assert_eq!(result, Ok((true, None)));

    // Retrieve the value.
    let result = test.get_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, Some("bar".into()));
}

#[test]
fn set_and_get_item_in_private() {
    let test = WebStorageTest::new_private();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let result = test.set_item(WebStorageType::Local, &url.origin(), "foo", "bar");
    assert_eq!(result, Ok((true, None)));

    // Retrieve the value.
    let result = test.get_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, Some("bar".into()));
}

#[test]
fn length_key_and_keys() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Insert two items.
    for (k, v) in [("foo", "v1"), ("bar", "v2")] {
        let _ = test.set_item(WebStorageType::Local, &url.origin(), k, v);
    }

    // Verify length.
    let result = test.length(WebStorageType::Local, &url.origin());
    assert_eq!(result, 2);

    // Verify key(0) returns one of the inserted keys.
    let result = test.key(WebStorageType::Local, &url.origin(), 0);
    let key0 = result.unwrap();
    assert!(key0 == "foo" || key0 == "bar");

    // Verify keys vector contains both keys.
    let result = test.keys(WebStorageType::Local, &url.origin());
    assert_eq!(result.len(), 2);
    assert!(result.contains(&"foo".to_string()));
    assert!(result.contains(&"bar".to_string()));
}

#[test]
fn remove_item_and_clear() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Insert items.
    for (k, v) in [("foo", "v1"), ("bar", "v2")] {
        let _ = test.set_item(WebStorageType::Local, &url.origin(), k, v);
    }

    // Remove one item and verify old value is returned.
    let result = test.remove_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, Some("v1".into()));

    // Removing again should return None.
    let result = test.remove_item(WebStorageType::Local, &url.origin(), "foo");
    assert_eq!(result, None);

    // Clear storage and verify it reported change.
    let result = test.clear(WebStorageType::Local, &url.origin());
    assert!(result);

    // Length should now be zero.
    let result = test.length(WebStorageType::Local, &url.origin());
    assert_eq!(result, 0);
}

fn test_origin_descriptors(
    test: WebStorageTest,
    storage_type: WebStorageType,
    survives_restart: bool,
) {
    let threads = test.threads();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let _ = test.set_item(storage_type, &url.origin(), "foo", "bar");

    // Verify descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    assert_eq!(descriptors.len(), 1);
    assert_eq!(descriptors[0].name, "https://example.com");

    // Restart storage threads.
    let test = test.restart();
    let threads = test.threads();

    // There should still be descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    if survives_restart {
        assert_eq!(descriptors.len(), 1);
        assert_eq!(descriptors[0].name, "https://example.com");
    } else {
        assert!(descriptors.is_empty());
    }
}

#[test]
fn origin_descriptors_session() {
    let test = WebStorageTest::new();
    test_origin_descriptors(
        test,
        WebStorageType::Session,
        /* survives_restart */ false,
    );
}

#[test]
fn origin_descriptors_local() {
    let test = WebStorageTest::new();
    test_origin_descriptors(
        test,
        WebStorageType::Local,
        /* survives_restart */ true,
    );
}

fn test_clear_data_for_sites(test: WebStorageTest, storage_type: WebStorageType) {
    let threads = test.threads();
    let url = ServoUrl::parse("https://example.com").unwrap();

    // Set a value.
    let _ = test.set_item(storage_type, &url.origin(), "foo", "bar");

    // Verify length.
    let result = test.length(storage_type, &url.origin());
    assert_eq!(result, 1);

    // Verify descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    assert_eq!(descriptors.len(), 1);

    // Clear site.
    threads.clear_webstorage_for_sites(storage_type, &["example.com"]);

    // Length should now be zero.
    let result = test.length(storage_type, &url.origin());
    assert_eq!(result, 0);

    // There should now be no descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    match storage_type {
        WebStorageType::Session => assert_eq!(descriptors.len(), 0),
        WebStorageType::Local =>
        // TODO: Fix localStorage to not create origin descriptors for
        // read only operations (the length check above).
        {
            assert_eq!(descriptors.len(), 1)
        },
    }

    // Restart storage threads.
    let test = test.restart();
    let threads = test.threads();

    // Length should still be zero.
    let result = test.length(storage_type, &url.origin());
    assert_eq!(result, 0);

    // There should still be no descriptors.
    let descriptors = threads.webstorage_origins(storage_type);
    match storage_type {
        WebStorageType::Session => assert_eq!(descriptors.len(), 0),
        WebStorageType::Local =>
        // TODO: Fix localStorage to not create origin descriptors for
        // read only operations (the length check above).
        {
            assert_eq!(descriptors.len(), 1)
        },
    }

    // Set a different value.
    let _ = test.set_item(storage_type, &url.origin(), "foo2", "bar2");

    // Verify the original value doesn't exist.
    let result = test.get_item(storage_type, &url.origin(), "foo");
    assert_eq!(result, None);
}

#[test]
fn clear_data_for_sites_session() {
    let test = WebStorageTest::new();
    test_clear_data_for_sites(test, WebStorageType::Session);
}

#[test]
fn clear_data_for_sites_local() {
    let test = WebStorageTest::new();
    test_clear_data_for_sites(test, WebStorageType::Local);
}

#[test]
fn clear_data_for_sites_local_private() {
    let test = WebStorageTest::new_private();
    test_clear_data_for_sites(test, WebStorageType::Local);
}

#[test]
fn no_storage_type_conflict() {
    // Ensures that editing session storage does not affect local storage and vice versa.
    let mut test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();
    test.set_item(
        WebStorageType::Local,
        &url.origin(),
        "key".into(),
        "local_value".into(),
    )
    .unwrap();
    // Set session storage item.
    test.set_item(
        WebStorageType::Session,
        &url.origin(),
        "key".into(),
        "session_value".into(),
    )
    .unwrap();
    // Shutdown threads to ensure data is cleared from session storage and local storage is loaded from disk
    test = test.restart();
    let result = test.get_item(WebStorageType::Local, &url.origin(), "key".into());
    assert_eq!(result, Some("local_value".into()));
    // Get session storage item.
    let result = test.get_item(WebStorageType::Session, &url.origin(), "key".into());
    assert_eq!(result, None);
}

/// Check 36 (#400, F9 and F34 (a)): a content process writes the sender for each answer, and a
/// process that has been taken over may drop its receiving end at once. The thread answers into
/// a sender that has no receiver; it used to `unwrap` that, and the thread, which every page's
/// storage shares, ended. Each message that is answered is sent here with a dead sender, and the
/// thread must still answer an ordinary request after all of them.
#[test]
fn an_answer_into_a_sender_with_no_receiver_does_not_end_the_thread() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://example.com").unwrap();
    let origin = url.origin();
    // A sender with no receiver, of whatever type each message takes.
    macro_rules! dead {
        () => {{
            let (sender, receiver) = base_channel::channel().unwrap();
            drop(receiver);
            sender
        }};
    }
    let storage_type = WebStorageType::Local;
    let threads = test.threads();

    let messages = vec![
        WebStorageThreadMsg::Length(dead!(), storage_type, TEST_WEBVIEW_ID, origin.clone()),
        WebStorageThreadMsg::Key(dead!(), storage_type, TEST_WEBVIEW_ID, origin.clone(), 0),
        WebStorageThreadMsg::Keys(dead!(), storage_type, TEST_WEBVIEW_ID, origin.clone()),
        // A new item, one that is the same, one that goes over the quota, and one that is the
        // first of a page that has no storage yet.
        WebStorageThreadMsg::SetItem(
            dead!(),
            storage_type,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "a".into(),
            "1".into(),
        ),
        WebStorageThreadMsg::SetItem(
            dead!(),
            storage_type,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "a".into(),
            "1".into(),
        ),
        WebStorageThreadMsg::SetItem(
            dead!(),
            storage_type,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "b".into(),
            "x".repeat(6 * 1024 * 1024),
        ),
        WebStorageThreadMsg::GetItem(
            dead!(),
            storage_type,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "a".into(),
        ),
        WebStorageThreadMsg::RemoveItem(
            dead!(),
            storage_type,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "a".into(),
        ),
        WebStorageThreadMsg::Clear(dead!(), storage_type, TEST_WEBVIEW_ID, origin.clone()),
        WebStorageThreadMsg::Length(
            dead!(),
            WebStorageType::Session,
            TEST_WEBVIEW_ID,
            origin.clone(),
        ),
    ];
    for message in messages {
        threads.send(message).expect("the thread is running");
    }

    // The thread read every message above, and is still running: an ordinary request is
    // answered.
    let result = test.set_item(storage_type, &origin, "foo", "bar");
    assert_eq!(result, Ok((true, None)));
    assert_eq!(
        test.get_item(storage_type, &origin, "foo"),
        Some("bar".into())
    );
}

/// Check 36 (#400, F9 and F34 (a)): the one answer that the test above does not reach, the
/// refusal of a page whose storage cannot be opened. The place where the origin's database
/// would be is a file here, so the storage cannot be created; the request is answered `Err(())`,
/// and when the sender has no receiver the thread must still go on.
#[test]
fn an_answer_for_a_page_whose_storage_cannot_be_opened_does_not_end_the_thread() {
    let test = WebStorageTest::new();
    let url = ServoUrl::parse("https://nostorage.example").unwrap();
    let origin = url.origin();
    let name = uuid::Uuid::new_v5(
        &uuid::Uuid::from_bytes([
            0x37, 0x9e, 0x56, 0xb0, 0x1a, 0x76, 0x44, 0xc5, 0xa4, 0xdb, 0xe2, 0x18, 0xc5, 0xc8,
            0xa3, 0x5d,
        ]),
        origin.ascii_serialization().as_bytes(),
    )
    .to_string();
    for directory in [&test.data_directory, &test.private_data_directory] {
        let directory = directory.as_ref().unwrap().path().join("webstorage");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(&name), b"not a directory").unwrap();
    }

    // Control: the storage of this origin cannot be made, so the answer is a refusal.
    assert_eq!(
        test.set_item(WebStorageType::Local, &origin, "a", "1"),
        Err(())
    );

    // The same request with a sender that has no receiver.
    let (sender, receiver) = base_channel::channel().unwrap();
    drop(receiver);
    test.threads()
        .send(WebStorageThreadMsg::SetItem(
            sender,
            WebStorageType::Local,
            TEST_WEBVIEW_ID,
            origin.clone(),
            "a".into(),
            "1".into(),
        ))
        .expect("the thread is running");

    // The thread is still running: another origin is answered.
    let other = ServoUrl::parse("https://example.org").unwrap().origin();
    assert_eq!(
        test.set_item(WebStorageType::Local, &other, "foo", "bar"),
        Ok((true, None))
    );
}
