// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cost of defining every interface of a realm eagerly, with the real glue (issue 18 of
//! `docs/design/boa-swap/milestone-4.md`): the time and the bytes of the interface objects and prototype objects of
//! the interfaces that the real `DomTypeHolder` of `script` exposes, beside milestone 3's 5.8 ms and 5.0 MB for the
//! page's realm and its threshold of 20 ms (`docs/design/boa-swap/interface-objects.md`, "Eager definition").
//!
//! `measure/define_interfaces.rs` of milestone 3 did what the generated `DefineDOMInterface` of each interface does,
//! with the library that the glue calls, for the shapes of the 589 WebIDL files, because the glue could not run
//! before `script` built on Boa. This program runs the glue itself: `define_all_exposed_interfaces::<DomTypeHolder>`
//! of `script`, which the generated `Wrap` of the real `Window` calls when the realm is made.
//!
//! The rows, each in a script thread that is made as the browser makes one (`script::test::real_window`), two
//! windows in one thread:
//!
//! 1. **load:** `about:blank` loaded into a webview of its own, as the constellation asks
//!    (`ScriptThread::spawn_pipeline`): the real `Window`, `WindowProxy`, `Document`, layout and parser, and the
//!    realm with every interface defined by the glue, all in one figure; the upper bound for the realm, which a
//!    page load does not time alone;
//! 2. **define:** the definition of that realm's interfaces alone: `define_all_exposed_interfaces`, which the
//!    generated `Wrap` of the `Window` calls, is observed at its start and its end
//!    (`script_bindings::boa::interface::observe_definition_of_all_interfaces`), and the time and the bytes between
//!    them are the figure. A second definition on the same realm would only look the objects up (0.06 ms and no
//!    bytes), so the definition is timed where it is made;
//! 3. **second:** a second `Window` loaded after the first, as row 1 (what the process has already allocated is
//!    not new);
//! 4. **second_define:** the definition inside the second load, as row 2.
//!
//! A realm of the simple class cannot stand in for a window, as milestone 3's program used one: the glue's
//! `ConstructorEnabled` of an interface such as `CookieStore` asks the realm's global for its `GlobalScope`. A
//! dedicated worker needs a real worker thread and has no row.
//!
//! Each run is a process of its own, so that the memory of one is not in the baseline of the next; the program
//! prints the median of the runs, with the least and the greatest in brackets. Build and run in release (the
//! example is the one thing of `script_tests` that is measured):
//!
//! ```sh
//! cargo run --release -p script_tests --no-default-features --features boa,dom-live-count --example define_interfaces_real
//! ```
//!
//! Options: `--runs 7` and `--raw` (print every run's line too).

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
        "define_interfaces_real measures the glue of script on Boa, on 64-bit targets: build with \
         --no-default-features --features boa"
    );
}

#[cfg(all(
    feature = "boa",
    not(feature = "spidermonkey"),
    target_pointer_width = "64"
))]
mod measure {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::process::Command;
    use std::sync::Arc;
    use std::time::Instant;

    use boa_gc::{control, force_collect};
    use embedder_traits::resources::ResourceBytes;
    use layout::LayoutFactoryImpl;
    use net::image_cache::ImageCacheFactoryImpl;
    use pixels::DefaultImageCodec;
    use script::test::real_window::{
        DefinitionPhase, Thread, observe_definition, with_a_script_thread,
    };

    // --- One run ------------------------------------------------------------------------------

    fn status_kib(key: &str) -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .unwrap_or_default()
            .lines()
            .find(|line| line.starts_with(key))
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|kib| kib.parse().ok())
            .unwrap_or(0)
    }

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

    #[derive(Clone, Copy)]
    struct Snapshot {
        rss_kib: u64,
        malloc: u64,
        gc: u64,
        allocations: u64,
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            rss_kib: status_kib("VmRSS:"),
            malloc: malloc_in_use(),
            gc: control::bytes_allocated() as u64,
            allocations: control::live_allocations() as u64,
        }
    }

    fn pause() -> f64 {
        let start = Instant::now();
        force_collect();
        start.elapsed().as_secs_f64() * 1000.0
    }

    /// The `key=value` group of one row, from what the thread held before and after, and the time.
    fn row(
        label: &str,
        interfaces: usize,
        before: &Snapshot,
        after: &Snapshot,
        define_ms: f64,
        collect: bool,
    ) -> String {
        // A row that is a part of a load has no collection of its own: what the load went on to make is in the
        // heap after it.
        let (collection_ms, kept) = if collect {
            (pause(), snapshot())
        } else {
            (0.0, *after)
        };
        format!(
            "{label}_interfaces={interfaces} {label}_ms={define_ms:.3} {label}_collection_ms={collection_ms:.3} \
             {label}_rss_kib={} {label}_malloc={} {label}_gc={} {label}_gc_allocations={} \
             {label}_gc_after_collection={}",
            after.rss_kib.saturating_sub(before.rss_kib),
            after.malloc.saturating_sub(before.malloc),
            after.gc.saturating_sub(before.gc),
            after.allocations.saturating_sub(before.allocations),
            kept.gc.saturating_sub(before.gc),
        )
    }

    /// How many of the properties of a window's global are functions with an upper-case name: what the engine's own
    /// globals have (`Object`, `Array`, …) and the interface objects.
    const COUNT_SCRIPT: &str = "Object.getOwnPropertyNames(globalThis).filter(\
        name => /^[A-Z]/.test(name) && typeof globalThis[name] === 'function').length";

    /// What the observer saw of the definition of the realm's interfaces, in the order of the loads.
    struct Definition {
        before: Snapshot,
        after: Snapshot,
        milliseconds: f64,
    }

    thread_local! {
        static STARTED: Cell<Option<(Snapshot, Instant)>> = const { Cell::new(None) };
        static DEFINITIONS: RefCell<Vec<Definition>> = const { RefCell::new(Vec::new()) };
    }

    /// Told by `define_all_exposed_interfaces` (what the generated `Wrap` of the `Window` calls): the time and the
    /// bytes between its two calls are the definition of every interface of the realm, nothing else.
    fn observe(phase: DefinitionPhase) {
        match phase {
            DefinitionPhase::Starting => {
                STARTED.with(|started| started.set(Some((snapshot(), Instant::now()))))
            },
            DefinitionPhase::Finished => {
                let started = STARTED.with(|started| started.take());
                let after = snapshot();
                if let Some((before, start)) = started {
                    let milliseconds = start.elapsed().as_secs_f64() * 1000.0;
                    DEFINITIONS.with(|all| {
                        all.borrow_mut().push(Definition {
                            before,
                            after,
                            milliseconds,
                        });
                    });
                }
            },
        }
    }

    /// Loads `about:blank` into a webview of its own: the real `Window`, as one figure. The definition of the realm
    /// that the load made is the next of `DEFINITIONS`.
    fn load_a_window(thread: &mut Thread, label: &str, interfaces: &mut usize) -> String {
        force_collect();
        let before = snapshot();
        let start = Instant::now();
        let page = thread.load_about_blank();
        let load_ms = start.elapsed().as_secs_f64() * 1000.0;
        let after = snapshot();
        *interfaces = thread.with_window(page, |window| window.eval_number(COUNT_SCRIPT) as usize);
        row(label, *interfaces, &before, &after, load_ms, true)
    }

    /// The row of the `which`th definition that the observer saw.
    fn definition_row(label: &str, interfaces: usize, which: usize) -> String {
        DEFINITIONS.with(|all| {
            let all = all.borrow();
            let definition = all
                .get(which)
                .expect("the load defined the interfaces of its realm");
            row(
                label,
                interfaces,
                &definition.before,
                &definition.after,
                definition.milliseconds,
                false,
            )
        })
    }

    fn child() {
        let layout = Arc::new(LayoutFactoryImpl());
        let image_cache = Arc::new(ImageCacheFactoryImpl::new(
            Arc::new(DefaultImageCodec),
            ResourceBytes::from_vec(vec![]),
        ));
        with_a_script_thread(layout, image_cache, |thread| {
            observe_definition(Some(observe));
            let mut out = Vec::new();
            let mut interfaces = 0;
            out.push(load_a_window(thread, "load", &mut interfaces));
            out.push(definition_row("define", interfaces, 0));
            out.push(load_a_window(thread, "second", &mut interfaces));
            out.push(definition_row("second_define", interfaces, 1));
            observe_definition(None);
            println!("RESULT {}", out.join(" "));
        });
    }

    // --- The parent -----------------------------------------------------------------------------

    struct Run {
        fields: HashMap<String, f64>,
    }

    fn run_child() -> (String, Run) {
        let exe = std::env::current_exe().expect("the path of this program");
        let output = Command::new(exe)
            .arg("--child")
            .output()
            .expect("the child starts");
        assert!(
            output.status.success(),
            "child failed: {}\n{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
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
            .filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?)))
            .collect();
        (line, Run { fields })
    }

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

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("--child") {
            child();
            return;
        }
        let runs: usize = args
            .iter()
            .position(|a| a == "--runs")
            .and_then(|i| args.get(i + 1))
            .map(|n| n.parse().expect("a number of runs"))
            .unwrap_or(7);
        let raw = args.iter().any(|a| a == "--raw");

        println!(
            "define_interfaces_real: {runs} runs, {}, {}",
            cpu_model(),
            if cfg!(debug_assertions) {
                "a DEBUG build: build with --release for figures"
            } else {
                "release"
            }
        );
        let results: Vec<(String, Run)> = (0..runs).map(|_| run_child()).collect();
        if raw {
            for (line, _) in &results {
                println!("{line}");
            }
        }
        println!();
        println!(
            "| realm | interfaces defined | define, ms | collection after it (frees nothing), ms | bytes, resident | bytes, malloc | bytes, collector | allocations in the collector |"
        );
        println!("| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
        for (label, what) in [
            (
                "load",
                "the real Window: about:blank loaded (realm, document, layout, parser)",
            ),
            (
                "define",
                "**every interface of that realm defined** (`define_all_exposed_interfaces`, inside the load)",
            ),
            ("second", "a second Window, loaded after the first"),
            (
                "second_define",
                "every interface of the second realm defined",
            ),
        ] {
            let column = |suffix: &str, scale: f64| {
                let row: Vec<f64> = results
                    .iter()
                    .map(|(_, run)| run.fields[&format!("{label}_{suffix}")] * scale)
                    .collect();
                spread(&row)
            };
            let show = |(median, least, greatest): (f64, f64, f64), digits: usize| {
                format!("{median:.digits$} ({least:.digits$} to {greatest:.digits$})")
            };
            println!(
                "| {what} | {} | {} | {} | {} | {} | {} | {} |",
                column("interfaces", 1.0).0,
                show(column("ms", 1.0), 1),
                show(column("collection_ms", 1.0), 1),
                show(column("rss_kib", 1024.0), 0),
                show(column("malloc", 1.0), 0),
                show(column("gc", 1.0), 0),
                show(column("gc_allocations", 1.0), 0),
            );
        }
    }
}
