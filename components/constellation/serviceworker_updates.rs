// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The state updates of service workers that pages still have to run a task for, which step 21 of
//! <https://w3c.github.io/ServiceWorker/#installation-algorithm> waits for.

use rustc_hash::FxHashMap;
use servo_base::id::{PipelineId, ServiceWorkerId};
use servo_url::ImmutableOrigin;

/// The origin of a service worker manager, and whether it is that of private pages.
pub(crate) type ServiceWorkerManagerKey = (ImmutableOrigin, bool);

/// How many workers of one manager can be waited for at once.
const MOST_PENDING_WORKERS: usize = 64;

/// For each page, how many tasks it has still to run.
type Pages = FxHashMap<PipelineId, usize>;

/// Each manager has updates of its own: the id of a worker is the manager's word, so it names a
/// worker only together with the manager. No worker is kept without a page to wait for.
#[derive(Default)]
pub(crate) struct PendingStateUpdates(
    FxHashMap<ServiceWorkerManagerKey, FxHashMap<ServiceWorkerId, Pages>>,
);

impl PendingStateUpdates {
    /// The pages `told` have been sent a state of `worker`. Returns whether nothing is waited
    /// for, so the manager is to be told at once to finish the install: no page has a task to
    /// run, or the manager already waits for as many workers as it can.
    #[must_use]
    pub(crate) fn begin(
        &mut self,
        manager: &ServiceWorkerManagerKey,
        worker: ServiceWorkerId,
        told: impl IntoIterator<Item = PipelineId>,
    ) -> bool {
        let mut told = told.into_iter().peekable();
        let waited_for = self.0.get(manager);
        if waited_for.is_none_or(|workers| !workers.contains_key(&worker)) &&
            (told.peek().is_none() ||
                waited_for.is_some_and(|workers| workers.len() >= MOST_PENDING_WORKERS))
        {
            return true;
        }
        let pages = self
            .0
            .entry(manager.clone())
            .or_default()
            .entry(worker)
            .or_default();
        for page in told {
            let tasks = pages.entry(page).or_insert(0);
            *tasks = tasks.saturating_add(1);
        }
        false
    }

    /// `page` has run one task for `worker`. Returns the manager that now has nothing left to
    /// wait for, if any.
    ///
    /// It is the manager that the page was told under. A redirect can have given the page
    /// another origin since, so `current`, the manager of its origin now, is only looked at first.
    #[must_use]
    pub(crate) fn done(
        &mut self,
        current: &ServiceWorkerManagerKey,
        worker: ServiceWorkerId,
        page: PipelineId,
    ) -> Option<ServiceWorkerManagerKey> {
        let lists = |workers: &FxHashMap<ServiceWorkerId, Pages>| {
            workers
                .get(&worker)
                .is_some_and(|pages| pages.contains_key(&page))
        };
        let manager = if self.0.get(current).is_some_and(lists) {
            current.clone()
        } else {
            self.0.iter().find(|(_, workers)| lists(workers))?.0.clone()
        };
        let workers = self.0.get_mut(&manager)?;
        let pages = workers.get_mut(&worker)?;
        let tasks = pages.get_mut(&page)?;
        *tasks = tasks.saturating_sub(1);
        if *tasks > 0 {
            return None;
        }
        pages.remove(&page);
        if !pages.is_empty() {
            return None;
        }
        workers.remove(&worker);
        if workers.is_empty() {
            self.0.remove(&manager);
        }
        Some(manager)
    }

    /// `page` is gone. Returns the workers for which it was the last one, each with its manager.
    #[must_use]
    pub(crate) fn page_gone(
        &mut self,
        page: PipelineId,
    ) -> Vec<(ServiceWorkerManagerKey, ServiceWorkerId)> {
        let mut finished = Vec::new();
        self.0.retain(|manager, workers| {
            workers.retain(|worker, pages| {
                pages.remove(&page);
                if pages.is_empty() {
                    finished.push((manager.clone(), *worker));
                }
                !pages.is_empty()
            });
            !workers.is_empty()
        });
        finished
    }

    /// `manager` has ended. Only a manager with a process of its own is heard to end.
    #[cfg(any(feature = "multiprocess", test))]
    pub(crate) fn manager_gone(&mut self, manager: &ServiceWorkerManagerKey) {
        self.0.remove(manager);
    }

    /// The private session, and with it each of its managers, has ended.
    pub(crate) fn private_session_ended(&mut self) {
        self.0.retain(|(_, is_private), _| !*is_private);
    }
}

#[cfg(test)]
mod tests {
    use servo_base::id::{Index, PipelineNamespaceId};
    use servo_url::ServoUrl;

    use super::*;

    fn page(index: u32) -> PipelineId {
        PipelineId {
            namespace_id: PipelineNamespaceId(1),
            index: Index::new(index).expect("an index"),
        }
    }

    fn worker(index: u32) -> ServiceWorkerId {
        ServiceWorkerId {
            namespace_id: PipelineNamespaceId(2),
            index: Index::new(index).expect("an index"),
        }
    }

    fn manager(url: &str, is_private: bool) -> ServiceWorkerManagerKey {
        (ServoUrl::parse(url).expect("a URL").origin(), is_private)
    }

    #[test]
    fn an_update_is_kept_for_its_manager_alone() {
        let ours = manager("https://a.example/", false);
        for other in [
            manager("https://b.example/", false),
            manager("https://a.example/", true),
        ] {
            let mut pending = PendingStateUpdates::default();
            assert!(!pending.begin(&ours, worker(1), [page(1)]));
            assert!(!pending.begin(&other, worker(1), [page(2)]));
            assert_eq!(pending.done(&ours, worker(1), page(1)), Some(ours.clone()));
            assert_eq!(
                pending.done(&other, worker(1), page(2)),
                Some(other.clone())
            );

            // The other manager says the id first, with no page to wait for.
            assert!(pending.begin(&other, worker(1), []));
            assert!(!pending.begin(&ours, worker(1), [page(1)]));
            assert_eq!(pending.done(&ours, worker(1), page(1)), Some(ours.clone()));
        }
    }

    #[test]
    fn a_redirected_page_answers_the_manager_that_told_it() {
        let before = manager("https://a.example/", false);
        let after = manager("https://b.example/", false);
        let mut pending = PendingStateUpdates::default();
        assert!(!pending.begin(&before, worker(1), [page(1)]));
        assert!(!pending.begin(&after, worker(1), [page(2)]));
        // The first page is at the second origin by the time it answers.
        assert_eq!(
            pending.done(&after, worker(1), page(1)),
            Some(before.clone())
        );
        assert_eq!(
            pending.done(&after, worker(1), page(2)),
            Some(after.clone())
        );
        assert!(pending.0.is_empty());
    }

    #[test]
    fn a_manager_has_a_bounded_number_of_updates_until_it_ends() {
        let ours = manager("https://a.example/", false);
        let private = manager("https://a.example/", true);
        let mut pending = PendingStateUpdates::default();
        for index in 1..=10_000 {
            assert!(pending.begin(&ours, worker(index), []));
        }
        assert!(pending.0.is_empty());

        let most = MOST_PENDING_WORKERS as u32;
        for index in 1..=most {
            assert!(!pending.begin(&ours, worker(index), [page(1)]));
        }
        assert!(pending.begin(&ours, worker(most + 1), [page(1)]));
        assert_eq!(pending.0[&ours].len(), MOST_PENDING_WORKERS);
        // A worker that is already waited for takes more pages, and another manager its own.
        assert!(!pending.begin(&ours, worker(1), [page(2)]));
        assert!(!pending.begin(&private, worker(1), [page(3)]));

        pending.manager_gone(&ours);
        assert!(!pending.0.contains_key(&ours));
        assert!(pending.0.contains_key(&private));
        pending.private_session_ended();
        assert!(pending.0.is_empty());
    }

    #[test]
    fn a_page_that_has_gone_is_not_waited_for() {
        let ours = manager("https://a.example/", false);
        let mut pending = PendingStateUpdates::default();
        assert!(!pending.begin(&ours, worker(1), [page(1), page(1)]));
        assert!(!pending.begin(&ours, worker(2), [page(1), page(2)]));
        assert_eq!(pending.page_gone(page(1)), vec![(ours.clone(), worker(1))]);
        assert_eq!(pending.done(&ours, worker(2), page(2)), Some(ours.clone()));
        assert!(pending.0.is_empty());
    }
}
