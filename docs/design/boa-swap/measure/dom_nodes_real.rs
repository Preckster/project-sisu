// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Issue 17 of `docs/design/boa-swap/milestone-4.md`, milestone 2's check (section 7 of
//! `milestone-2-check.md`) with the real structs: the pause of one collection and the bytes per node of
//! a tree of the real `Node`, `Element` and `Text` of `script` in Boa's collector, with and without
//! wrappers, to be put beside the model of `dom_nodes.rs` (216 bytes for a node and 749 for a wrapped
//! one at 1,000,000 nodes, and its pauses).
//!
//! It is the program of `dom_nodes.rs` with the model replaced by `script::test::real_nodes`: the real
//! structs, made by their constructors with no document (a real `Document` needs a `Window` and a script
//! thread, and the real glue that runs them is issue 18's), linked as a DOM tree (parent, first and last
//! child, siblings), and wrapped through the real `HasPrototype` ids. Each run is a process of its own, so
//! that the memory of one run is not in the next one's baseline.
//!
//! # The trees
//!
//! | kind      | What every node is |
//! | --------- | ------------------ |
//! | `node`    | A bare `Node`. |
//! | `element` | An `Element`, a `div` with no attributes. |
//! | `text`    | A `Text` of 16 bytes. |
//! | `page`    | Elements and texts in turn. |
//!
//! The root is always a `Node`. Each parent has up to eight children, level by level, as in `dom_nodes.rs`.
//!
//! # The modes
//!
//! | mode    | What it builds |
//! | ------- | -------------- |
//! | `eager` | Every node has its page wrapper, made when it is reflected (D4). One node in ten is then reached from script (`wrapper.set("expando", ..)`), as in `dom_nodes.rs`. |
//! | `none`  | No node has a wrapper. |
//! | `lazy`  | No wrapper is made until script reaches the node, and one node in ten is reached. |
//!
//! Run it in a release build, with the count of live objects on, from the root of a checkout (in the build
//! container, through `ws-run`):
//!
//! ```sh
//! cargo run --release -p script_tests --no-default-features --features boa,dom-live-count \
//!     --example dom_nodes_real
//! ```
//!
//! Options (the default of each is the first value): `--sizes 100000,1000000`, `--runs 5`,
//! `--kinds node,element,text,page`, `--modes eager,none,lazy`, and `--raw` (print every run's line too).

fn main() {
    #[cfg(all(
        feature = "boa",
        not(feature = "spidermonkey"),
        target_pointer_width = "64"
    ))]
    measure::main();

    #[cfg(not(all(
        feature = "boa",
        not(feature = "spidermonkey"),
        target_pointer_width = "64"
    )))]
    eprintln!(
        "dom_nodes_real measures script on Boa, on a 64-bit target: build with \
         --no-default-features --features boa,dom-live-count"
    );
}

#[cfg(all(
    feature = "boa",
    not(feature = "spidermonkey"),
    target_pointer_width = "64"
))]
mod measure {
    use std::collections::HashMap;
    use std::process::Command;
    use std::time::Instant;

    use boa_engine::gc::{control, force_collect};
    use boa_engine::object::JsObject;
    use boa_engine::{Context, JsValue, js_string};
    use js::dom::{
        PAGE_WORLD, install_world, live_objects, live_wrappers, set_world_prototype,
        shut_down_thread,
    };
    use script::test::real_nodes::{Kind, Reached, build, prototype_ids};
    use script::test::size_of;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Mode {
        Eager,
        Bare,
        Lazy,
    }

    impl Mode {
        const ALL: [Mode; 3] = [Mode::Eager, Mode::Bare, Mode::Lazy];

        fn name(self) -> &'static str {
            match self {
                Mode::Eager => "eager",
                Mode::Bare => "none",
                Mode::Lazy => "lazy",
            }
        }

        fn parse(text: &str) -> Mode {
            Mode::ALL
                .into_iter()
                .find(|mode| mode.name() == text)
                .unwrap_or_else(|| panic!("no such mode: {text}"))
        }
    }

    // --- The measuring ----------------------------------------------------------------------

    #[derive(Clone, Copy, Default)]
    struct Snapshot {
        rss_kib: u64,
        peak_kib: u64,
        malloc_bytes: u64,
        gc_bytes: u64,
        gc_allocations: u64,
        collections: u64,
    }

    fn status_kib(key: &str) -> u64 {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        status
            .lines()
            .find(|line| line.starts_with(key))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|kib| kib.parse().ok())
            .unwrap_or(0)
    }

    /// What `malloc` has handed out and not had back: the part of the resident memory that is
    /// in use and not kept by the allocator. The child runs on its main thread, so this is the
    /// one arena that it uses.
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    fn malloc_in_use() -> u64 {
        // SAFETY: `mallinfo2` has no preconditions.
        let info = unsafe { libc::mallinfo2() };
        (info.uordblks + info.hblkhd) as u64
    }

    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    fn malloc_in_use() -> u64 {
        0
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            rss_kib: status_kib("VmRSS:"),
            peak_kib: status_kib("VmHWM:"),
            malloc_bytes: malloc_in_use(),
            gc_bytes: control::bytes_allocated() as u64,
            gc_allocations: control::live_allocations() as u64,
            collections: control::collections() as u64,
        }
    }

    fn pause() -> f64 {
        let start = Instant::now();
        force_collect();
        start.elapsed().as_secs_f64() * 1000.0
    }

    fn median(mut row: Vec<f64>) -> f64 {
        row.sort_by(f64::total_cmp);
        row[row.len() / 2]
    }

    /// Reaches a wrapper from script, as the probe's `gcpause` did: makes it if it is not there,
    /// and gives it one property.
    fn touch(node: Reached<'_>, i: usize, context: &mut Context) {
        let wrapper = node.wrapper(context);
        wrapper
            .set(
                js_string!("expando"),
                JsValue::from(i as i32),
                false,
                context,
            )
            .expect("set");
    }

    /// One run, in this process: prints one line, `RESULT key=value ...`.
    fn child(kind: Kind, mode: Mode, n: usize) {
        let mut context = Context::default();
        install_world(&mut context, PAGE_WORLD);
        let prototype = JsObject::with_object_proto(context.intrinsics());
        for id in prototype_ids() {
            set_world_prototype(&mut context, id, &prototype);
        }
        force_collect();
        let start = snapshot();

        let reached = mode != Mode::Bare;
        let wall = Instant::now();
        let root = build(&mut context, kind, mode == Mode::Eager, n, |node, i, cx| {
            if reached {
                touch(node, i, cx);
            }
        });
        let tree_ms = wall.elapsed().as_secs_f64() * 1000.0;
        let built = snapshot();
        let live_before = live_objects().unwrap_or(0);
        let wrappers_before = live_wrappers().unwrap_or(0);

        let mut pauses = Vec::new();
        for _ in 0..5 {
            pauses.push(pause());
        }
        let after = snapshot();

        // Drop the tree and collect: it frees everything.
        drop(root);
        let free_ms = pause();
        let left = snapshot();
        let live_after = live_objects().unwrap_or(usize::MAX);
        let wrappers_after = live_wrappers().unwrap_or(usize::MAX);
        let allocations_after = control::live_allocations() as u64;

        // What is left in the heap is the context's own, and the prototype that this function
        // holds. It is dropped here, and the thread is shut down with the context.
        drop(prototype);
        // SAFETY: the tree is dropped above and nothing else holds a handle; the context is handed over.
        let report = unsafe { shut_down_thread(Some(context)) };

        let signed = |a: u64, b: u64| a as i64 - b as i64;
        println!(
            "RESULT kind={} mode={} n={n} tree_ms={tree_ms:.1} rss_kib={} malloc_b={} gc_b={} gc_allocs={} \
             collections={} peak_kib={} pauses={} free_ms={free_ms:.2} \
             live_before={live_before} wrappers_before={wrappers_before} live_after={live_after} \
             wrappers_after={wrappers_after} allocations_left={} malloc_left_b={} \
             teardown_clean={} rss_after_kib={}",
            kind.name(),
            mode.name(),
            signed(built.rss_kib, start.rss_kib),
            signed(built.malloc_bytes, start.malloc_bytes),
            signed(built.gc_bytes, start.gc_bytes),
            signed(built.gc_allocations, start.gc_allocations),
            built.collections - start.collections,
            built.peak_kib,
            pauses
                .iter()
                .map(|p| format!("{p:.3}"))
                .collect::<Vec<_>>()
                .join(","),
            signed(allocations_after, start.gc_allocations),
            signed(left.malloc_bytes, start.malloc_bytes),
            report.is_clean(),
            signed(after.rss_kib, start.rss_kib),
        );
    }

    // --- The parent -------------------------------------------------------------------------

    struct Run {
        fields: HashMap<String, String>,
    }

    impl Run {
        fn number(&self, key: &str) -> f64 {
            self.fields[key].parse().unwrap_or(f64::NAN)
        }

        fn pauses(&self) -> Vec<f64> {
            self.fields["pauses"]
                .split(',')
                .map(|p| p.parse().expect("a pause"))
                .collect()
        }
    }

    fn run_child(kind: Kind, mode: Mode, n: usize) -> (String, Run) {
        let exe = std::env::current_exe().expect("the path of this program");
        let output = Command::new(exe)
            .args(["--child", kind.name(), mode.name(), &n.to_string()])
            .output()
            .expect("the child starts");
        assert!(
            output.status.success(),
            "child {} {} {n} failed: {}",
            kind.name(),
            mode.name(),
            String::from_utf8_lossy(&output.stderr)
        );
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let line = text
            .lines()
            .find(|line| line.starts_with("RESULT "))
            .expect("a result line")
            .to_owned();
        let fields = line
            .split_whitespace()
            .skip(1)
            .filter_map(|pair| pair.split_once('='))
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        (line, Run { fields })
    }

    /// Median, least and greatest of a row of figures.
    fn spread(row: &[f64]) -> (f64, f64, f64) {
        let mut sorted = row.to_vec();
        sorted.sort_by(f64::total_cmp);
        (
            sorted[sorted.len() / 2],
            sorted[0],
            sorted[sorted.len() - 1],
        )
    }

    fn cpu_model() -> String {
        std::fs::read_to_string("/proc/cpuinfo")
            .unwrap_or_default()
            .lines()
            .find(|line| line.starts_with("model name"))
            .and_then(|line| line.split_once(':'))
            .map(|(_, model)| model.trim().to_owned())
            .unwrap_or_else(|| "unknown".to_owned())
    }

    fn sizes_report() {
        println!("Sizes of the real structs (tests/unit/script/size_of.rs asserts them):");
        println!("  Dom<Node>               {}", size_of::Dom());
        println!("  Option<Dom<Node>>       {}", size_of::OptionDom());
        println!("  Reflector               {}", size_of::Reflector());
        println!("  EventTarget             {}", size_of::EventTarget());
        println!("  Node                    {}", size_of::Node());
        println!("  Element                 {}", size_of::Element());
        println!("  CharacterData           {}", size_of::CharacterData());
        println!("  Text                    {}", size_of::Text());
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("--child") {
            child(
                Kind::parse(&args[1]),
                Mode::parse(&args[2]),
                args[3].parse().expect("a size"),
            );
            return;
        }
        let option = |name: &str| {
            args.iter()
                .position(|arg| arg == name)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        let sizes: Vec<usize> = option("--sizes")
            .unwrap_or_else(|| "100000,1000000".to_owned())
            .split(',')
            .map(|size| size.parse().expect("a size"))
            .collect();
        let runs: usize = option("--runs").map_or(5, |r| r.parse().expect("a number of runs"));
        let kinds: Vec<Kind> = option("--kinds")
            .unwrap_or_else(|| "node,element,text,page".to_owned())
            .split(',')
            .map(Kind::parse)
            .collect();
        let modes: Vec<Mode> = option("--modes")
            .unwrap_or_else(|| "eager,none,lazy".to_owned())
            .split(',')
            .map(Mode::parse)
            .collect();
        let raw = args.iter().any(|arg| arg == "--raw");

        println!(
            "dom_nodes_real: {} runs of each, each in a process of its own; {}, {} CPUs, {}",
            runs,
            cpu_model(),
            std::thread::available_parallelism().map_or(0, |n| n.get()),
            if cfg!(debug_assertions) {
                "DEBUG build (not for the record)"
            } else {
                "release build"
            }
        );
        sizes_report();
        println!();

        let mut lines = Vec::new();
        let mut failures = 0;
        println!(
            "| nodes | kind | mode | pause, frees nothing, ms | tree freed, ms | build, ms | B per node, resident | B per node, malloc | B per node, collector | allocations per node | left behind after the tree is freed, B per node | peak resident, MiB |"
        );
        println!("| ---: | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
        for &n in &sizes {
            for &kind in &kinds {
                for &mode in &modes {
                    let results: Vec<Run> = (0..runs)
                        .map(|_| {
                            let (line, run) = run_child(kind, mode, n);
                            lines.push(line);
                            run
                        })
                        .collect();
                    for run in &results {
                        let clean = run.fields["teardown_clean"] == "true" &&
                            run.number("live_before") == n as f64 &&
                            run.number("live_after") == 0.0 &&
                            run.number("wrappers_after") == 0.0;
                        if !clean {
                            failures += 1;
                            eprintln!(
                                "NOT CLEAN: {n} {} {}: {:?}",
                                kind.name(),
                                mode.name(),
                                run.fields
                            );
                        }
                    }
                    let per_run_pause: Vec<f64> =
                        results.iter().map(|run| median(run.pauses())).collect();
                    let all_pauses: Vec<f64> = results.iter().flat_map(Run::pauses).collect();
                    let (pause_median, _, _) = spread(&per_run_pause);
                    let (_, pause_least, pause_greatest) = spread(&all_pauses);
                    let free = spread(
                        &results
                            .iter()
                            .map(|r| r.number("free_ms"))
                            .collect::<Vec<_>>(),
                    );
                    let build = spread(
                        &results
                            .iter()
                            .map(|r| r.number("tree_ms"))
                            .collect::<Vec<_>>(),
                    );
                    // Bytes for each node. The resident figure is in KiB.
                    let per_node = |key: &str, scale: f64| {
                        spread(
                            &results
                                .iter()
                                .map(|r| r.number(key) * scale / n as f64)
                                .collect::<Vec<_>>(),
                        )
                    };
                    let resident = per_node("rss_kib", 1024.0);
                    let left_behind = per_node("malloc_left_b", 1.0);
                    let malloc = per_node("malloc_b", 1.0);
                    let collector = per_node("gc_b", 1.0);
                    let allocations = per_node("gc_allocs", 1.0);
                    let peak = spread(
                        &results
                            .iter()
                            .map(|r| r.number("peak_kib") / 1024.0)
                            .collect::<Vec<_>>(),
                    );
                    println!(
                        "| {n} | {} | {} | {pause_median:.2} [{pause_least:.2} to {pause_greatest:.2}] | {:.2} [{:.2} to {:.2}] | {:.0} | {:.1} [{:.1} to {:.1}] | {:.1} [{:.1} to {:.1}] | {:.1} | {:.2} | {:.2} | {:.0} |",
                        kind.name(),
                        mode.name(),
                        free.0,
                        free.1,
                        free.2,
                        build.0,
                        resident.0,
                        resident.1,
                        resident.2,
                        malloc.0,
                        malloc.1,
                        malloc.2,
                        collector.0,
                        allocations.0,
                        left_behind.0,
                        peak.0,
                    );
                }
            }
        }
        println!();
        let total = sizes.len() * kinds.len() * modes.len() * runs;
        println!(
            "After each tree was dropped and collected, and again after `shut_down_thread`, no DOM object and no wrapper was alive in {} of {} runs.",
            total - failures,
            total
        );
        if raw {
            println!();
            for line in &lines {
                println!("{line}");
            }
        }
        assert_eq!(
            failures, 0,
            "a tree left DOM objects, wrappers or allocations"
        );
    }
}
