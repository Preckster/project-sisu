// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! One budget of descriptors of the first process for **all content processes together** (#532).
//!
//! What a content process may make the first process hold is bounded for each process
//! ([`crate::AnswerBounds`]), but a few processes at their bounds together have more than the
//! first process may have open. So every descriptor that is held for a content process is also
//! taken from one [`DescriptorBudget`], which is the first process's limit less a **reserve**
//! (a quarter) that no content process can take: the first process's own files, sockets and
//! services, and the descriptors of a message while it is being read.
//!
//! The first half of the budget is for whoever asks. Above it, a process may hold at most **half
//! of what the others leave**, never more than [`GUARANTEED_DESCRIPTORS`] and never less than
//! [`LEAST_DESCRIPTORS`]: processes that are at their bounds leave room for the next one.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

/// What one sender of a content process costs the first process: three descriptors for the
/// channel that answers into it ([`crate::answers`]) and one for what the answer waits for (a
/// connection of the network, a file).
pub const DESCRIPTORS_OF_A_SENDER: usize = 4;

/// What a channel that the first process makes to have an answer pass through it costs: the one
/// that watches a fetch's answer, and each one that an answer to another message comes back on.
pub const DESCRIPTORS_OF_A_CHANNEL: usize = 2;

/// What a content process costs before it has asked for anything: the receiving ends of its
/// gates and the threads that answer it.
pub const DESCRIPTORS_OF_A_PROCESS: usize = 32;

/// How many descriptors a process that is over the shared half of the budget may still hold, when
/// the others leave room for twice as many. An honest page stays below it: a content process has
/// at most 100 fetches under way (`net_traits::MOST_FETCHES_AT_ONCE`), of 6 descriptors at the
/// most.
pub const GUARANTEED_DESCRIPTORS: usize = 768;

/// What a process may hold above the shared half even when the others have left little.
pub const LEAST_DESCRIPTORS: usize = 96;

/// How many prefetches of one process are under way at once. A prefetch carries no sender, so
/// nothing else counts it, and it is only a hint: what is over this is dropped. It is small, so
/// that what a page reads ahead does not take the share of the requests that it then makes.
pub const MOST_PREFETCHES: usize = 16;

/// How many WebSockets one process has at once.
pub const MOST_WEBSOCKETS: usize = 200;

/// One of a bounded number of things that a process has at once, given back when dropped.
#[derive(Debug)]
pub(crate) struct Slot(Arc<AtomicUsize>);

impl Slot {
    /// One more of those that `count` counts, unless there are `most`.
    pub(crate) fn take(count: &Arc<AtomicUsize>, most: usize) -> Option<Slot> {
        if count.fetch_add(1, Ordering::Relaxed) >= most {
            count.fetch_sub(1, Ordering::Relaxed);
            return None;
        }
        Some(Slot(Arc::clone(count)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// The descriptors of the first process that content processes may use, all of them together.
#[derive(Debug)]
pub struct DescriptorBudget {
    /// The most that all processes together may hold: the limit less the reserve.
    most: usize,
    /// How much of `most` is for whoever asks.
    shared: usize,
    used: AtomicUsize,
}

impl DescriptorBudget {
    /// The budget for a first process that may have `limit` descriptors open. A quarter of them
    /// is its reserve.
    pub fn for_limit(limit: u64) -> Arc<DescriptorBudget> {
        let limit = usize::try_from(limit).unwrap_or(usize::MAX);
        DescriptorBudget::of(limit - limit / 4)
    }

    /// No bound: for a test of the bounds of one process.
    pub fn unlimited() -> Arc<DescriptorBudget> {
        DescriptorBudget::of(usize::MAX)
    }

    fn of(most: usize) -> Arc<DescriptorBudget> {
        Arc::new(DescriptorBudget {
            most,
            shared: most / 2,
            used: AtomicUsize::new(0),
        })
    }

    /// The budget of this process, the first: made from its limit on open descriptors when the
    /// first content process's record is, after the limit has been raised.
    pub fn of_this_process() -> Arc<DescriptorBudget> {
        static BUDGET: OnceLock<Arc<DescriptorBudget>> = OnceLock::new();
        Arc::clone(BUDGET.get_or_init(|| {
            DescriptorBudget::for_limit(
                preck_process::soft_limit().unwrap_or(preck_process::FIRST_PROCESS_DESCRIPTORS),
            )
        }))
    }

    /// The most that all content processes together may hold.
    pub fn most(&self) -> usize {
        self.most
    }

    /// What they hold now.
    pub fn used(&self) -> usize {
        self.used.load(Ordering::Relaxed)
    }

    /// Count `cost` descriptors that are held whatever the budget says (a process has started).
    pub(crate) fn charge(&self, cost: usize) {
        self.used.fetch_add(cost, Ordering::Relaxed);
    }

    pub(crate) fn release(&self, cost: usize) {
        self.used.fetch_sub(cost, Ordering::Relaxed);
    }

    /// Take `cost` descriptors for a process that holds `own` (which counts them too), or why it
    /// may not.
    pub(crate) fn take(
        self: &Arc<Self>,
        own: &Arc<AtomicUsize>,
        cost: usize,
    ) -> Result<HeldDescriptors, String> {
        let own_before = own.fetch_add(cost, Ordering::Relaxed);
        // A loop of its own: `fetch_update` is deprecated, and `try_update` is newer than the
        // minimum Rust version.
        let mut used = self.used.load(Ordering::Relaxed);
        let taken = loop {
            let Some(after) = used.checked_add(cost).filter(|after| *after <= self.most) else {
                break Err(used);
            };
            if after > self.shared {
                let left_by_others = self.most - used.saturating_sub(own_before);
                let allowed = (left_by_others / 2).clamp(LEAST_DESCRIPTORS, GUARANTEED_DESCRIPTORS);
                if own_before + cost > allowed {
                    break Err(used);
                }
            }
            match self
                .used
                .compare_exchange_weak(used, after, Ordering::Relaxed, Ordering::Relaxed)
            {
                Ok(_) => break Ok(()),
                Err(now) => used = now,
            }
        };
        match taken {
            Ok(()) => Ok(HeldDescriptors {
                budget: Arc::clone(self),
                own: Arc::clone(own),
                cost,
            }),
            Err(used) => {
                own.fetch_sub(cost, Ordering::Relaxed);
                Err(format!(
                    "the content processes together hold {used} of the {} descriptors that the \
                     first process has for them, {own_before} of them for this one",
                    self.most
                ))
            },
        }
    }
}

/// Descriptors that are held for a content process, given back when this is dropped.
#[derive(Debug)]
pub struct HeldDescriptors {
    budget: Arc<DescriptorBudget>,
    own: Arc<AtomicUsize>,
    cost: usize,
}

impl Drop for HeldDescriptors {
    fn drop(&mut self) {
        self.budget.release(self.cost);
        self.own.fetch_sub(self.cost, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Take senders for one process until it is refused, at most `most` of them.
    fn fill(budget: &Arc<DescriptorBudget>, most: usize) -> Vec<HeldDescriptors> {
        let own = Arc::new(AtomicUsize::new(0));
        (0..most)
            .map_while(|_| budget.take(&own, DESCRIPTORS_OF_A_SENDER).ok())
            .collect()
    }

    #[test]
    fn a_quarter_of_the_limit_is_the_first_process_own() {
        let budget = DescriptorBudget::for_limit(8192);
        assert_eq!(budget.most(), 6144);
        let processes: Vec<_> = (0..100).map(|_| fill(&budget, 1024)).collect();
        assert!(budget.used() <= 6144, "{}", budget.used());
        // And nearly all of it is to be had.
        assert!(budget.used() > 5900, "{}", budget.used());
        drop(processes);
        assert_eq!(budget.used(), 0);
    }

    #[test]
    fn processes_at_their_bounds_leave_room_for_the_next() {
        let budget = DescriptorBudget::for_limit(8192);
        let taken: Vec<_> = (0..3).map(|_| fill(&budget, 1024)).collect();
        assert_eq!(taken[0].len(), 768, "the shared half");
        assert_eq!(taken[1].len(), GUARANTEED_DESCRIPTORS / 4);
        assert_eq!(taken[2].len(), GUARANTEED_DESCRIPTORS / 4);
        // The fourth process has all that an honest page needs.
        assert_eq!(fill(&budget, 1024).len(), GUARANTEED_DESCRIPTORS / 4);
    }

    #[test]
    fn four_processes_of_400_senders_have_them_all() {
        let budget = DescriptorBudget::for_limit(8192);
        // Each has 100 under way at once, as the content process does with fetches.
        for processes in 1..=4 {
            let taken: Vec<_> = (0..processes).map(|_| fill(&budget, 100)).collect();
            assert!(taken.iter().all(|taken| taken.len() == 100));
        }
    }

    #[test]
    fn what_is_refused_is_not_counted() {
        let budget = DescriptorBudget::for_limit(64);
        let own = Arc::new(AtomicUsize::new(0));
        assert!(budget.take(&own, 49).is_err());
        assert_eq!((budget.used(), own.load(Ordering::Relaxed)), (0, 0));
        let held = budget.take(&own, 48).expect("all of it");
        assert_eq!((budget.used(), own.load(Ordering::Relaxed)), (48, 48));
        drop(held);
        assert_eq!((budget.used(), own.load(Ordering::Relaxed)), (0, 0));
    }
}
