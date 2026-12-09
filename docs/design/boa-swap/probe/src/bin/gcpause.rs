// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Probe: how long does one collection of Boa's heap take when it holds a
//! DOM-sized number of live objects?
//!
//! Builds a tree of `n` nodes, each a `Gc` allocation with a parent link, a
//! child list and (for one node in ten) a JavaScript wrapper object carrying
//! one property, then times `force_collect()` with everything still alive.

use std::time::Instant;

use boa_engine::{Context, JsData, JsObject, JsValue, js_string};
use boa_gc::{Finalize, Gc, GcRefCell, Trace, force_collect};

#[derive(Trace, Finalize)]
struct Node {
    parent: GcRefCell<Option<Gc<Node>>>,
    children: GcRefCell<Vec<Gc<Node>>>,
    wrapper: GcRefCell<Option<JsObject>>,
    #[unsafe_ignore_trace]
    _payload: [u64; 12],
}

#[derive(Trace, Finalize, JsData)]
struct Wrapper {
    node: Gc<Node>,
}

fn new_node() -> Gc<Node> {
    Gc::new(Node {
        parent: GcRefCell::new(None),
        children: GcRefCell::new(Vec::new()),
        wrapper: GcRefCell::new(None),
        _payload: [0; 12],
    })
}

fn resident_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|kib| kib.parse().ok())
        .unwrap_or(0)
}

fn main() {
    let context = &mut Context::default();
    for n in [10_000usize, 100_000, 1_000_000] {
        let before = resident_kib();
        let start = Instant::now();
        let root = new_node();
        let mut level = vec![root.clone()];
        let mut made = 1;
        'build: loop {
            let mut next = Vec::new();
            for parent in &level {
                for _ in 0..8 {
                    if made == n {
                        break 'build;
                    }
                    let child = new_node();
                    *child.parent.borrow_mut() = Some(parent.clone());
                    if made % 10 == 0 {
                        let wrapper = JsObject::from_proto_and_data(
                            None,
                            Wrapper {
                                node: child.clone(),
                            },
                        );
                        wrapper
                            .set(
                                js_string!("expando"),
                                JsValue::from(made as i32),
                                false,
                                context,
                            )
                            .expect("set");
                        *child.wrapper.borrow_mut() = Some(wrapper);
                    }
                    parent.children.borrow_mut().push(child.clone());
                    next.push(child);
                    made += 1;
                }
            }
            level = next;
        }
        drop(level);
        let build = start.elapsed();
        let mut pauses = Vec::new();
        for _ in 0..5 {
            let start = Instant::now();
            force_collect();
            pauses.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        pauses.sort_by(f64::total_cmp);
        let after = resident_kib();
        println!(
            "{n:>9} live nodes: built in {:>6.0} ms (collections during the build included); \
             one full collection: median {:>7.2} ms (min {:.2}, max {:.2}); \
             resident memory grew by {} KiB",
            build.as_secs_f64() * 1000.0,
            pauses[2],
            pauses[0],
            pauses[4],
            after.saturating_sub(before),
        );
        drop(root);
        force_collect();
    }
}
