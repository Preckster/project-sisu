// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The cost of defining every interface of a realm eagerly (issue 10 of `docs/design/boa-swap/milestone-3.md`,
//! decision D7): the time and the bytes of the interface objects and prototype objects of the 589 WebIDL files in
//! one realm, in a second one, and in a worker's.
//!
//! The generated glue is generic over `DomTypes` and cannot run before milestone 4, so the program does what the
//! generated `DefineDOMInterface` of each interface does, with the library that the glue calls
//! (`js::dom::interface::create_interface`), for the **shapes** of the real interfaces: `interface_shapes.tsv`,
//! which `interface_shapes.py` writes from the 589 files with Stylo's `css-properties.json` (615 objects: the
//! interfaces, the namespaces and the callback interfaces that have constants). Each shape gives the interface's
//! parent, the globals it is exposed in, whether it has an interface object, the `length`, and how many operations,
//! attributes (and how many of them have a setter), constants and conditional members it has. A member is a native
//! function (the same one for all: what a native function costs in the collector does not depend on its body), its
//! name is a leaked string, and a conditional member has a condition that says yes (the generated condition asks
//! `Guard::expose`, whose cost is a preference lookup: it is not in these figures, and the PR says by how much it
//! could change them). The tables are made before the clock starts, as the generated ones are constants.
//!
//! The parents are defined first, as `GetProtoObject` of the parent does, and an interface is defined in a realm
//! only if it is exposed in that realm's global. The three realms of a run are:
//!
//! 1. **the page's:** a global exposed as `Window`, world 0;
//! 2. **a second realm** exposed as `Window` too (an `<iframe>`, or another page's world), world 1, in the same
//!    process and after the first, so that what the process has already allocated is not new;
//! 3. **a dedicated worker's:** exposed as `DedicatedWorkerGlobalScope`.
//!
//! For each it prints the time to define every interface (`Instant`), the bytes (what `malloc` has handed out, what
//! the collector holds, and the resident memory) and the time of one collection that frees nothing after it. Each
//! run is a process of its own, so that the memory of one is not in the baseline of the next; the program prints
//! the median of the runs, with the least and the greatest in brackets.
//!
//! Run it in a release build:
//!
//! ```sh
//! cargo run --release -p preck-js --no-default-features --features boa --example define_interfaces
//! ```
//!
//! Options: `--runs 7`, `--raw` (print every run's line too) and `--shapes <file>` (a file of the same form).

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
        "define_interfaces measures js::dom, which is there on Boa and on 64-bit targets only: \
         build with --no-default-features --features boa"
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
    use std::ptr::NonNull;
    use std::time::Instant;

    use boa_engine::gc::{control, force_collect};
    use js::dom::interface::{
        Attributes, Constant, ConstantGroup, ConstantValue, Context, Function, InterfaceObjects,
        InterfaceSpec, JsObject, JsResult, JsValue, Member, PrototypeBase,
        create_callback_interface_object, create_interface, create_namespace_object,
    };
    use js::dom::{install_world, set_world_exposure};
    use js::interop::pointer_to_object;
    use js::jsapi::JSObject;
    use js::realm::AutoRealm;
    use js::rooted;
    use js::rust::wrappers2::JS_NewGlobalObject;
    use js::rust::{HandleObject, JSEngine, RealmOptions, Runtime, SIMPLE_GLOBAL_CLASS};

    /// The globals that a realm of this program is exposed as, by the names of `Exposed=` and with the bit that
    /// `Globals` has for each (only the number matters here, as the world's exposure).
    const WINDOW: &str = "Window";
    const WORKER: &str = "DedicatedWorkerGlobalScope";

    // --- The shapes -------------------------------------------------------------------------

    struct Shape {
        name: String,
        kind: String,
        parent: Option<usize>,
        exposure: Vec<String>,
        has_interface_object: bool,
        length: u32,
        operations: usize,
        attributes: usize,
        settable: usize,
        statics: usize,
        constants: usize,
        conditional: usize,
    }

    /// The shapes of the file, in its order (by name), with each parent as the index of its row.
    fn parse(text: &str) -> Vec<Shape> {
        let rows: Vec<Vec<&str>> = text
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(|line| line.split('\t').collect())
            .collect();
        let index: HashMap<&str, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| (row[0], i))
            .collect();
        rows.iter()
            .map(|row| {
                assert_eq!(row.len(), 12, "a row of the shapes file: {row:?}");
                let number = |i: usize| row[i].parse::<usize>().expect("a number");
                Shape {
                    name: row[0].to_owned(),
                    kind: row[1].to_owned(),
                    parent: (row[2] != "-").then(|| {
                        *index.get(row[2]).unwrap_or_else(|| {
                            panic!("the parent {} of {} is not a row", row[2], row[0])
                        })
                    }),
                    exposure: row[3].split(',').map(str::to_owned).collect(),
                    has_interface_object: number(4) == 1,
                    length: number(5) as u32,
                    operations: number(6),
                    attributes: number(7),
                    settable: number(8),
                    statics: number(9),
                    constants: number(10),
                    conditional: number(11),
                }
            })
            .collect()
    }

    // --- The tables, made before the clock starts ---------------------------------------------

    fn native(_this: &JsValue, _args: &[JsValue], _context: &mut Context) -> JsResult<JsValue> {
        Ok(JsValue::undefined())
    }

    fn yes(_cx: &mut js::context::JSContext, _obj: HandleObject, _global: HandleObject) -> bool {
        true
    }

    /// What the generated constants are for one interface: leaked, as a generated `const` is for the process.
    struct Tables {
        members: &'static [Member],
        static_members: &'static [Member],
        constants: &'static [ConstantGroup],
    }

    fn leak<T>(items: Vec<T>) -> &'static [T] {
        Box::leak(items.into_boxed_slice())
    }

    fn name(prefix: &str, i: usize) -> &'static str {
        Box::leak(format!("{prefix}{i}").into_boxed_str())
    }

    fn tables(shape: &Shape) -> Tables {
        let mut conditional = shape.conditional;
        let mut condition = || {
            (conditional > 0).then(|| {
                conditional -= 1;
                yes as js::dom::interface::Condition
            })
        };
        let mut members = Vec::new();
        for i in 0..shape.operations {
            members.push(Member {
                name: name("operation", i),
                length: 0,
                function: Function::Method(native),
                attributes: Attributes::OPERATION,
                condition: condition(),
            });
        }
        for i in 0..shape.attributes {
            members.push(Member {
                name: name("attribute", i),
                length: 0,
                function: Function::Accessor {
                    getter: native,
                    setter: (i < shape.settable).then_some(native as _),
                },
                attributes: Attributes::ATTRIBUTE,
                condition: condition(),
            });
        }
        let static_members = (0..shape.statics)
            .map(|i| Member {
                name: name("static", i),
                length: 0,
                function: Function::Method(native),
                attributes: Attributes::OPERATION,
                condition: None,
            })
            .collect();
        let constants = if shape.constants == 0 {
            Vec::new()
        } else {
            vec![ConstantGroup {
                condition: None,
                constants: leak(
                    (0..shape.constants)
                        .map(|i| Constant {
                            name: name("CONSTANT_", i),
                            value: ConstantValue::Int(i as i32),
                        })
                        .collect(),
                ),
            }]
        };
        Tables {
            members: leak(members),
            static_members: leak(static_members),
            constants: leak(constants),
        }
    }

    // --- Defining a realm ---------------------------------------------------------------------

    /// What a realm has defined so far: the objects of each interface, by the row of its shape.
    struct Realm<'a> {
        shapes: &'a [Shape],
        tables: &'a [Tables],
        made: Vec<Option<InterfaceObjects>>,
        count: usize,
    }

    impl Realm<'_> {
        /// `CreateInterfaceObjects` of the interface `i`, parent first, as `GetProtoObject` and
        /// `GetConstructorObject` of the parent make it (the world's tables hold what is made).
        fn define(&mut self, realm: &mut AutoRealm<'_>, global: &JsObject, i: usize) {
            if self.made[i].is_some() {
                return;
            }
            let shape = &self.shapes[i];
            if let Some(parent) = shape.parent {
                self.define(realm, global, parent);
            }
            let (parent_prototype, parent_interface) =
                match shape.parent.and_then(|p| self.made[p].as_ref()) {
                    Some(parent) => (Some(parent.prototype.clone()), parent.interface.clone()),
                    None => (None, None),
                };
            let tables = &self.tables[i];
            let leaked: &'static str = Box::leak(shape.name.clone().into_boxed_str());
            let constructor_id = (self.shapes.len() + i) as u16;
            // A namespace and a callback interface that has constants have one object and no prototype object.
            if shape.kind != "interface" {
                let object = if shape.kind == "namespace" {
                    create_namespace_object(
                        realm,
                        global,
                        leaked,
                        constructor_id,
                        tables.members,
                        tables.constants,
                    )
                } else {
                    create_callback_interface_object(
                        realm,
                        global,
                        leaked,
                        constructor_id,
                        tables.constants,
                    )
                };
                self.made[i] = Some(InterfaceObjects {
                    prototype: object,
                    interface: None,
                });
                self.count += 1;
                return;
            }
            let objects = create_interface(
                realm,
                global,
                &InterfaceSpec {
                    name: leaked,
                    // The ids are the rows': the generated enum is in depth-first order of the same set.
                    prototype_id: i as u16,
                    constructor_id: Some(constructor_id),
                    parent_prototype: parent_prototype.as_ref(),
                    base: PrototypeBase::Object,
                    parent_interface: parent_interface.as_ref(),
                    members: tables.members,
                    static_members: tables.static_members,
                    constants: tables.constants,
                    has_interface_object: shape.has_interface_object,
                    length: shape.length,
                    constructor: None,
                    factory_functions: &[],
                },
            );
            self.made[i] = Some(objects);
            self.count += 1;
        }

        /// Every interface that is exposed in `global_name`'s kind of global, in the order of the file.
        fn define_exposed(
            &mut self,
            realm: &mut AutoRealm<'_>,
            global: &JsObject,
            exposed_as: &str,
        ) {
            for i in 0..self.shapes.len() {
                if self.shapes[i].exposure.iter().any(|g| g == exposed_as) {
                    self.define(realm, global, i);
                }
            }
        }
    }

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

    /// Makes a global exposed as `exposed_as`, in the world `world`, and defines every interface that it exposes.
    /// Prints one `key=value` group for it.
    fn one_realm(
        runtime: &mut Runtime,
        shapes: &[Shape],
        tables: &[Tables],
        label: &str,
        world: u32,
        exposed_as: &str,
        out: &mut Vec<String>,
    ) {
        let cx = runtime.cx();
        let options = RealmOptions::default();
        // SAFETY: a new global of the simple class, as the engine's own tests make one.
        let global_object = unsafe {
            JS_NewGlobalObject(
                cx,
                &SIMPLE_GLOBAL_CLASS,
                std::ptr::null_mut(),
                js::jsapi::OnNewGlobalHookOption::FireOnNewGlobalHook,
                &*options,
            )
        };
        rooted!(&in(cx) let global = global_object);
        assert!(!global.get().is_null(), "no global");
        let mut realm = AutoRealm::new_from_handle(cx, global.handle());
        install_world(&mut realm, world);
        // Only that the realm is exposed as something: the bit is not the generated one.
        set_world_exposure(&mut realm, 1);
        let global_js: JsObject = {
            let pointer = NonNull::<JSObject>::new(global.get()).expect("a global");
            // SAFETY: the global is rooted for as long as the realm is.
            unsafe { pointer_to_object(pointer) }
        };

        force_collect();
        let before = snapshot();
        let mut state = Realm {
            shapes,
            tables,
            made: (0..shapes.len()).map(|_| None).collect(),
            count: 0,
        };
        let start = Instant::now();
        state.define_exposed(&mut realm, &global_js, exposed_as);
        let define_ms = start.elapsed().as_secs_f64() * 1000.0;
        let after = snapshot();
        let collection_ms = pause();
        let kept = snapshot();

        out.push(format!(
            "{label}_interfaces={} {label}_ms={define_ms:.3} {label}_collection_ms={collection_ms:.3} \
             {label}_rss_kib={} {label}_malloc={} {label}_gc={} {label}_gc_allocations={} \
             {label}_gc_after_collection={}",
            state.count,
            after.rss_kib.saturating_sub(before.rss_kib),
            after.malloc.saturating_sub(before.malloc),
            after.gc.saturating_sub(before.gc),
            after.allocations.saturating_sub(before.allocations),
            kept.gc.saturating_sub(before.gc),
        ));
        // Keep the objects until the end of the realm's block: they are what is measured.
        drop(state);
    }

    fn child(shapes_text: &str) {
        let shapes = parse(shapes_text);
        let tables: Vec<Tables> = shapes.iter().map(tables).collect();
        let engine = JSEngine::init().expect("the engine starts");
        let mut runtime = Runtime::new(engine.handle());
        let mut out = Vec::new();
        out.push(format!("shapes={}", shapes.len()));
        one_realm(&mut runtime, &shapes, &tables, "page", 0, WINDOW, &mut out);
        one_realm(
            &mut runtime,
            &shapes,
            &tables,
            "second",
            1,
            WINDOW,
            &mut out,
        );
        one_realm(
            &mut runtime,
            &shapes,
            &tables,
            "worker",
            2,
            WORKER,
            &mut out,
        );
        println!("RESULT {}", out.join(" "));
    }

    // --- The parent -----------------------------------------------------------------------------

    struct Run {
        fields: HashMap<String, f64>,
    }

    fn run_child(shapes_file: &Option<String>) -> (String, Run) {
        let exe = std::env::current_exe().expect("the path of this program");
        let mut command = Command::new(exe);
        command.arg("--child");
        if let Some(file) = shapes_file {
            command.arg(file);
        }
        let output = command.output().expect("the child starts");
        assert!(
            output.status.success(),
            "child failed: {}",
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
        let shapes_file = args
            .iter()
            .position(|a| a == "--shapes")
            .and_then(|i| args.get(i + 1).cloned());
        if args.first().map(String::as_str) == Some("--child") {
            let text = match args.get(1) {
                Some(file) => std::fs::read_to_string(file).expect("the shapes file"),
                None => include_str!("interface_shapes.tsv").to_owned(),
            };
            child(&text);
            return;
        }
        let runs: usize = args
            .iter()
            .position(|a| a == "--runs")
            .and_then(|i| args.get(i + 1))
            .map(|n| n.parse().expect("a number of runs"))
            .unwrap_or(7);
        let raw = args.iter().any(|a| a == "--raw");

        let text = match &shapes_file {
            Some(file) => std::fs::read_to_string(file).expect("the shapes file"),
            None => include_str!("interface_shapes.tsv").to_owned(),
        };
        let shapes = parse(&text);
        let exposed = |global: &str| {
            shapes
                .iter()
                .filter(|s| s.exposure.iter().any(|g| g == global))
                .count()
        };
        println!(
            "define_interfaces: {} shapes ({} exposed as {WINDOW}, {} as {WORKER}), {} runs, {}, {}",
            shapes.len(),
            exposed(WINDOW),
            exposed(WORKER),
            runs,
            cpu_model(),
            if cfg!(debug_assertions) {
                "a DEBUG build: build with --release for figures"
            } else {
                "release"
            }
        );
        println!(
            "  members: {} operations, {} attributes ({} with setters), {} static, {} constants, {} conditional",
            shapes.iter().map(|s| s.operations).sum::<usize>(),
            shapes.iter().map(|s| s.attributes).sum::<usize>(),
            shapes.iter().map(|s| s.settable).sum::<usize>(),
            shapes.iter().map(|s| s.statics).sum::<usize>(),
            shapes.iter().map(|s| s.constants).sum::<usize>(),
            shapes.iter().map(|s| s.conditional).sum::<usize>(),
        );
        let results: Vec<(String, Run)> = (0..runs).map(|_| run_child(&shapes_file)).collect();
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
            ("page", "the page's realm (Window)"),
            ("second", "a second Window realm"),
            ("worker", "a dedicated worker's realm"),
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
