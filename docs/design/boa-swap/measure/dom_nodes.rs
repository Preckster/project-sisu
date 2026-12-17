// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The milestone's check (issue 17 of `docs/design/boa-swap/milestone-2.md`): the pause of one
//! collection and the bytes per node of a tree of DOM objects in Boa's collector, with and
//! without wrappers, to be put beside the figures of the probe's `gcpause`.
//!
//! It builds a tree of `n` nodes of a model that has the fields of Servo's `Node` in the same
//! types (section 3, item 2 of the milestone document: `Node` itself is in `components/script`,
//! which does not build on Boa before milestone 4), wires it as a DOM tree (parent, first and
//! last child, previous and next sibling, owner document), and records, for each size:
//!
//! - the time of one full collection that frees nothing (the median of five, as `gcpause`);
//! - the bytes per node: the growth of the process's resident memory over the nodes, the growth
//!   of what `malloc` has handed out, and the collector's own counters (`control::bytes_allocated`
//!   and `control::live_allocations`);
//! - the time of the collection that frees the whole tree after the roots are dropped, and the
//!   number of live DOM objects and wrappers after it, which must be zero (issue 14).
//!
//! # The modes
//!
//! | mode      | What it builds |
//! | --------- | -------------- |
//! | `eager`   | Every node has its page wrapper, made when the node is reflected (decision D4). One node in ten is reached from script, as `gcpause` did (`wrapper.set("expando", ..)`). |
//! | `none`    | No node has a wrapper. |
//! | `lazy`    | The other way to decide D4: no wrapper is made until script reaches the node, and one node in ten is reached, as above. |
//! | `objects` | `none`, then one `JsObject` with the data of a wrapper for each node, held outside the collector, with no box and no table: what a wrapper would cost if `*mut JSObject` were the object itself (the topic `raw-handles`). The figures are the difference over the tree that was built before. |
//! | `boxed`   | As `objects`, but each wrapper also has one box and one entry in a table of weak handles, as the stand-in had until #150 (`ObjBox` and `OBJECT_BOXES` of `preck/js/src/boa/object.rs` at `dev` `ef100dc7`, before that issue; they are copied here because the stand-in no longer has them). The difference between the two modes is what the boxes cost, and `eager` is now close to `none` plus `objects`. |
//! | `events`  | Issue 16 of milestone 3. `n` events (a model of `Event` in the types of `js::dom`: a reflector, the type, the flags, the time stamp, the target and the current target as handles), each with its page wrapper made when it is reflected, in a world whose interface has no unforgeable member. Not a tree, so the figures are bytes for each event. |
//! | `events-unforgeable` | `events` in a world whose interface has `[LegacyUnforgeable] readonly attribute boolean isTrusted`, as `Event` has: the world has the holder that `js::dom::interface::create_unforgeable_holder` makes, and `wrap` gives each wrapper its property. The difference from `events` is the bytes that the property costs (the program asserts that the wrapper has it here, and has not in `events`). |
//!
//! Each run is a process of its own (the program starts itself for each run), so that the memory
//! of one run is not in the next one's baseline and the allocator starts from nothing each
//! time. The program prints the median of the runs, with the least and the greatest in brackets.
//!
//! Run it in a release build, with the count of live objects on:
//!
//! ```sh
//! cargo run --release -p preck-js --no-default-features --features boa,dom-live-count \
//!     --example dom_nodes
//! ```
//!
//! Options (the default of each is the first value): `--sizes 10000,100000,1000000`,
//! `--runs 5`, `--modes eager,none,lazy,objects,boxed` (the two modes of events are asked for by name:
//! `--modes events,events-unforgeable --sizes 100000`), and `--raw` (print every run's line too).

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
        "dom_nodes measures js::dom, which is there on Boa and on 64-bit targets only: \
         build with --no-default-features --features boa,dom-live-count"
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
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    use std::process::Command;
    use std::time::Instant;

    use boa_engine::gc::{Finalize, Gc, Trace, WeakGc, control, empty_trace, force_collect};
    use boa_engine::object::JsObject;
    use boa_engine::realm::Realm;
    use boa_engine::{Context, JsData, JsResult, JsValue, js_string};
    use js::context::in_native_function;
    use js::dom::interface::{Attributes, Function, Member, create_unforgeable_holder};
    use js::dom::{
        ContextAccess, Dom, DomObject, DomRefCell, DomRoot, DomStruct, HasPrototype, Inherits,
        MaybeUnreflectedDom, MutNullableDom, PAGE_WORLD, PrototypeInitializer, Reflector,
        install_world, live_objects, live_wrappers, set_world_prototype, shut_down_thread,
        wrap_object,
    };

    // --- The model --------------------------------------------------------------------------

    const NODE_ID: u16 = 1;
    const DOCUMENT_ID: u16 = 2;
    const EVENT_ID: u16 = 3;

    /// What a node's `handlers` hold when there are any (an `EventListenerMap` in Servo). No node
    /// of the tree has any, as in a parsed page: the field is `None`.
    #[derive(Finalize)]
    struct Handlers {
        _bytes: [u64; 6],
    }

    // SAFETY: it holds no handle of the collector.
    unsafe impl Trace for Handlers {
        empty_trace!();
    }

    /// What a node's `rare_data` holds when there is any (`NodeRareData` in Servo).
    #[derive(Finalize)]
    struct RareData {
        _bytes: [u64; 8],
    }

    // SAFETY: as above.
    unsafe impl Trace for RareData {
        empty_trace!();
    }

    /// Servo's `EventTarget`: a reflector and the listeners.
    #[repr(C)]
    #[derive(Trace, Finalize)]
    struct EventTarget {
        reflector: Reflector,
        handlers: DomRefCell<Option<Box<Handlers>>>,
    }

    /// Servo's `Node`, field for field, in the types of `js::dom` (`components/script/dom/node/
    /// node.rs`). `layout_data` is `#[no_trace]` there, and here.
    #[repr(C)]
    #[derive(Trace, Finalize)]
    struct Node {
        eventtarget: EventTarget,
        parent_node: MutNullableDom<Node>,
        first_child: MutNullableDom<Node>,
        last_child: MutNullableDom<Node>,
        next_sibling: MutNullableDom<Node>,
        prev_sibling: MutNullableDom<Node>,
        owner_doc: MutNullableDom<Document>,
        rare_data: DomRefCell<Option<Box<RareData>>>,
        #[unsafe_ignore_trace]
        children_count: Cell<u32>,
        #[unsafe_ignore_trace]
        flags: Cell<u16>,
        #[unsafe_ignore_trace]
        inclusive_descendants_version: Cell<u64>,
        #[unsafe_ignore_trace]
        layout_data: DomRefCell<Option<Box<[u64; 4]>>>,
    }

    /// The document: a node that every other node has as its owner.
    #[repr(C)]
    #[derive(Trace, Finalize)]
    struct Document {
        node: Node,
    }

    // SAFETY (all the impls of `DomStruct`, `DomObject` and `Inherits` below): each struct is
    // `#[repr(C)]`, aligned to 8, starts with a `Reflector` (directly or through its parent), and
    // is only made by the functions below, which put it in the collector at once.
    unsafe impl DomStruct for EventTarget {}
    unsafe impl DomStruct for Node {}
    unsafe impl DomStruct for Document {}

    // SAFETY: see above; `Node` is the parent of `Document`.
    unsafe impl DomObject for Node {
        type ReflectorType = ();

        fn reflector(&self) -> &Reflector {
            &self.eventtarget.reflector
        }

        fn derives(proto_id: u16) -> bool {
            matches!(proto_id, NODE_ID | DOCUMENT_ID)
        }
    }

    // SAFETY: see above.
    unsafe impl DomObject for Document {
        type ReflectorType = ();

        fn reflector(&self) -> &Reflector {
            self.node.reflector()
        }

        fn derives(proto_id: u16) -> bool {
            proto_id == DOCUMENT_ID
        }
    }

    // SAFETY: a document starts with a node, and `is_instance` asks the object's prototype id.
    unsafe impl Inherits<Node> for Document {
        fn is_instance(node: &Node) -> bool {
            Document::derives(node.reflector().proto_id())
        }
    }

    impl PrototypeInitializer for Node {
        fn set_proto_id(&mut self, id: u16) {
            PrototypeInitializer::set_proto_id(&mut self.eventtarget.reflector, id);
        }
    }

    impl PrototypeInitializer for Document {
        fn set_proto_id(&mut self, id: u16) {
            self.node.set_proto_id(id);
        }
    }

    impl HasPrototype for Node {
        const PROTOTYPE_ID: u16 = NODE_ID;
    }

    impl HasPrototype for Document {
        const PROTOTYPE_ID: u16 = DOCUMENT_ID;
    }

    /// A struct aligned to 16 (the most `js::dom` allows), for the assertions of sizes.
    #[repr(C, align(16))]
    #[derive(Finalize)]
    struct Aligned16 {
        _bytes: [u8; 16],
    }

    // SAFETY: it holds no handle of the collector.
    unsafe impl Trace for Aligned16 {
        empty_trace!();
    }

    // SAFETY: `#[repr(C)]`, aligned to 16, no parent.
    unsafe impl DomStruct for Aligned16 {}

    // Issue 8: a handle is one word, and the absence of one costs nothing, for a type aligned to
    // 8 and for one aligned to 16. Asserted when the program is built.
    const _: () = {
        assert!(size_of::<Dom<Node>>() == 8);
        assert!(size_of::<Option<Dom<Node>>>() == 8);
        assert!(size_of::<DomRoot<Node>>() == 8);
        assert!(size_of::<Option<DomRoot<Node>>>() == 8);
        assert!(size_of::<Dom<Aligned16>>() == 8);
        assert!(size_of::<Option<Dom<Aligned16>>>() == 8);
        assert!(size_of::<DomRoot<Aligned16>>() == 8);
        assert!(size_of::<Option<DomRoot<Aligned16>>>() == 8);
        assert!(size_of::<MutNullableDom<Node>>() == 8);
    };

    fn node_value(document: Option<&Document>) -> Node {
        Node {
            eventtarget: EventTarget {
                reflector: Reflector::new(),
                handlers: DomRefCell::new(None),
            },
            parent_node: MutNullableDom::new(None),
            first_child: MutNullableDom::new(None),
            last_child: MutNullableDom::new(None),
            next_sibling: MutNullableDom::new(None),
            prev_sibling: MutNullableDom::new(None),
            owner_doc: MutNullableDom::new(document),
            rare_data: DomRefCell::new(None),
            children_count: Cell::new(0),
            flags: Cell::new(0),
            inclusive_descendants_version: Cell::new(0),
            layout_data: DomRefCell::new(None),
        }
    }

    // --- The model of an event (issue 16 of milestone 3) --------------------------------------

    /// Servo's `Event`, as far as its size goes: a reflector, the two targets as handles, the type, the flags, the
    /// time stamp and the phase (`components/script/dom/event/event.rs`). It is a model: the figure that matters
    /// is the difference between a world that has an unforgeable member for it and one that has none.
    #[repr(C)]
    #[derive(Trace, Finalize)]
    #[allow(dead_code)]
    struct Event {
        reflector: Reflector,
        target: MutNullableDom<Node>,
        current_target: MutNullableDom<Node>,
        #[unsafe_ignore_trace]
        type_: [u64; 2],
        #[unsafe_ignore_trace]
        flags: Cell<u32>,
        #[unsafe_ignore_trace]
        time_stamp: u64,
        #[unsafe_ignore_trace]
        phase: Cell<u16>,
    }

    // SAFETY: `#[repr(C)]`, aligned to 8, starts with a `Reflector`, and is only made by `event_value` and put
    // in the collector at once.
    unsafe impl DomStruct for Event {}

    // SAFETY: see above; no interface derives from `Event` here.
    unsafe impl DomObject for Event {
        type ReflectorType = ();

        fn reflector(&self) -> &Reflector {
            &self.reflector
        }

        fn derives(proto_id: u16) -> bool {
            proto_id == EVENT_ID
        }
    }

    impl PrototypeInitializer for Event {
        fn set_proto_id(&mut self, id: u16) {
            PrototypeInitializer::set_proto_id(&mut self.reflector, id);
        }
    }

    impl HasPrototype for Event {
        const PROTOTYPE_ID: u16 = EVENT_ID;
    }

    fn event_value() -> Event {
        Event {
            reflector: Reflector::new(),
            target: MutNullableDom::new(None),
            current_target: MutNullableDom::new(None),
            type_: [0; 2],
            flags: Cell::new(0),
            time_stamp: 0,
            phase: Cell::new(0),
        }
    }

    /// The getter of `isTrusted`: what a generated entry point is, with nothing to convert.
    fn is_trusted(_this: &JsValue, _args: &[JsValue], _context: &mut Context) -> JsResult<JsValue> {
        Ok(JsValue::from(true))
    }

    /// `BindingTables::<D>::UNFORGEABLE_MEMBERS` of `Event`.
    const UNFORGEABLE_MEMBERS: &[Member] = &[Member {
        name: "isTrusted",
        length: 0,
        function: Function::Accessor {
            getter: is_trusted,
            setter: None,
        },
        attributes: Attributes::UNFORGEABLE_ATTRIBUTE,
        condition: None,
    }];

    // --- The boxes of the stand-in as they were until #150, copied ---------------------------

    /// What `*mut JSObject` pointed at on the stand-in until #150: `ObjBox` of
    /// `preck/js/src/boa/object.rs`. The stand-in no longer has it; the mode `boxed` is what
    /// shows what it cost.
    #[derive(Trace, Finalize)]
    struct BoxLike {
        obj: JsObject,
        realm: Realm,
    }

    thread_local! {
        /// The stand-in's table, which found a box again from its object (`OBJECT_BOXES`).
        static TABLE: RefCell<HashMap<u64, Vec<WeakGc<BoxLike>>>> = RefCell::new(HashMap::new());
    }

    /// `object_box` of the stand-in as it was, line for line.
    fn object_box(obj: &JsObject, realm: &Realm) -> Gc<BoxLike> {
        TABLE.with(|boxes| {
            let mut boxes = boxes.borrow_mut();
            let mut hasher = DefaultHasher::new();
            obj.hash(&mut hasher);
            let bucket = boxes.entry(hasher.finish()).or_default();
            let mut found = None;
            bucket.retain(|weak| match weak.upgrade() {
                Some(existing) => {
                    if JsObject::equals(&existing.obj, obj) {
                        found = Some(existing);
                    }
                    true
                },
                None => false,
            });
            if let Some(existing) = found {
                return existing;
            }
            let created = Gc::new(BoxLike {
                obj: obj.clone(),
                realm: realm.clone(),
            });
            bucket.push(WeakGc::new(&created));
            created
        })
    }

    /// The data of a wrapper, with the fields of `WrapperData` in `js::dom`.
    #[derive(Trace, Finalize, JsData)]
    struct WrapperLike {
        _base: Dom<Node>,
        _realm: Realm,
        #[unsafe_ignore_trace]
        _world: u32,
    }

    // --- The modes --------------------------------------------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Mode {
        Eager,
        Bare,
        Lazy,
        Objects,
        Boxed,
        Events,
        EventsUnforgeable,
    }

    impl Mode {
        const ALL: [Mode; 7] = [
            Mode::Eager,
            Mode::Bare,
            Mode::Lazy,
            Mode::Objects,
            Mode::Boxed,
            Mode::Events,
            Mode::EventsUnforgeable,
        ];

        fn name(self) -> &'static str {
            match self {
                Mode::Eager => "eager",
                Mode::Bare => "none",
                Mode::Lazy => "lazy",
                Mode::Objects => "objects",
                Mode::Boxed => "boxed",
                Mode::Events => "events",
                Mode::EventsUnforgeable => "events-unforgeable",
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
    fn touch(node: &Node, i: usize, context: &mut Context) {
        let wrapper = wrap_object(node, context);
        wrapper
            .set(
                js_string!("expando"),
                JsValue::from(i as i32),
                false,
                context,
            )
            .expect("set");
    }

    /// Builds the tree: the document and `n - 1` nodes under it, each parent with up to eight
    /// children, level by level, as `gcpause` did. Returns the document, as the one root.
    fn build(context: &mut Context, mode: Mode, n: usize) -> DomRoot<Document> {
        let eager = mode == Mode::Eager;
        let reached = matches!(mode, Mode::Eager | Mode::Lazy);

        let unreflected = MaybeUnreflectedDom::from_box(Box::new(Document {
            node: node_value(None),
        }));
        let document = if eager {
            unreflected.reflect_in_realm(context)
        } else {
            unreflected.into_root()
        };
        let root: DomRoot<Node> = DomRoot::from_ref(&document.node);
        if reached {
            touch(&root, 0, context);
        }

        let mut level = vec![root];
        let mut made = 1;
        'levels: loop {
            let mut next = Vec::new();
            for parent in &level {
                let mut last: Option<DomRoot<Node>> = None;
                for _ in 0..8 {
                    if made == n {
                        break 'levels;
                    }
                    let unreflected =
                        MaybeUnreflectedDom::from_box(Box::new(node_value(Some(&*document))));
                    let child = if eager {
                        unreflected.reflect_in_realm(context)
                    } else {
                        unreflected.into_root()
                    };
                    child.parent_node.set(Some(&**parent));
                    match &last {
                        Some(previous) => {
                            previous.next_sibling.set(Some(&*child));
                            child.prev_sibling.set(Some(&**previous));
                        },
                        None => parent.first_child.set(Some(&*child)),
                    }
                    parent.last_child.set(Some(&*child));
                    parent
                        .children_count
                        .set(parent.children_count.get().wrapping_add(1));
                    if reached && made % 10 == 0 {
                        touch(&child, made, context);
                    }
                    last = Some(child.clone());
                    next.push(child);
                    made += 1;
                }
            }
            level = next;
        }
        document
    }

    /// Calls `visit` on every node under `root`, root included, depth first.
    fn walk(root: DomRoot<Node>, mut visit: impl FnMut(&Node)) {
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            visit(&node);
            if let Some(sibling) = node.next_sibling.get() {
                stack.push(sibling);
            }
            if let Some(child) = node.first_child.get() {
                stack.push(child);
            }
        }
    }

    /// One run of `events` or `events-unforgeable`, in this process: `n` events, each with its page wrapper, in a
    /// world whose prototype table has the interface's prototype and, for the second mode, the holder of the
    /// interface's unforgeable member (`create_unforgeable_holder`, which the generated `CreateInterfaceObjects`
    /// calls). Prints a line of the same keys as `child`, so that the parent reads both.
    fn child_events(mode: Mode, n: usize) {
        let unforgeable = mode == Mode::EventsUnforgeable;
        let mut context = Context::default();
        install_world(&mut context, PAGE_WORLD);
        let prototype = JsObject::with_object_proto(context.intrinsics());
        set_world_prototype(&mut context, EVENT_ID, &prototype);
        if unforgeable {
            in_native_function(&mut context, |cx| {
                let global = cx.boa_context().global_object();
                create_unforgeable_holder(cx, &global, EVENT_ID, UNFORGEABLE_MEMBERS);
            })
            .expect("the holder is made");
        }
        // The events are held in a vector of 8 bytes for each, which `held` tells the parent to take off the
        // resident memory. It is reserved before the snapshot, so that `malloc` counts it in the baseline.
        let held: u64 = 8;
        let mut events: Vec<DomRoot<Event>> = Vec::with_capacity(n);
        force_collect();
        let start = snapshot();

        let wall = Instant::now();
        for _ in 0..n {
            events.push(
                MaybeUnreflectedDom::from_box(Box::new(event_value()))
                    .reflect_in_realm(&mut context),
            );
        }
        let tree_ms = wall.elapsed().as_secs_f64() * 1000.0;
        let built = snapshot();
        let live_before = live_objects().unwrap_or(0);
        let wrappers_before = live_wrappers().unwrap_or(0);

        // The mode is what it says: the wrapper has the property in one and not in the other.
        let wrapper = wrap_object(&*events[0], &mut context);
        let has = wrapper
            .has_own_property(js_string!("isTrusted"), &mut context)
            .expect("the wrapper is an ordinary object");
        assert_eq!(
            has, unforgeable,
            "the wrapper has isTrusted exactly when the world has a holder"
        );
        drop(wrapper);

        let mut pauses = Vec::new();
        for _ in 0..5 {
            pauses.push(pause());
        }
        let after = snapshot();

        drop(events);
        let free_ms = pause();
        let left = snapshot();
        let live_after = live_objects().unwrap_or(usize::MAX);
        let wrappers_after = live_wrappers().unwrap_or(usize::MAX);
        let allocations_after = control::live_allocations() as u64;
        drop(prototype);
        // SAFETY: the events are dropped above and nothing else holds a handle; the context is handed over.
        let report = unsafe { shut_down_thread(Some(context)) };

        let signed = |a: u64, b: u64| a as i64 - b as i64;
        println!(
            "RESULT mode={} n={n} tree_ms={tree_ms:.1} rss_kib={} malloc_b={} gc_b={} gc_allocs={} \
             collections={} held={held} peak_kib={} pauses={} free_ms={free_ms:.2} \
             live_before={live_before} wrappers_before={wrappers_before} live_after={live_after} \
             wrappers_after={wrappers_after} allocations_left={} malloc_left_b={} \
             teardown_clean={} rss_after_kib={}",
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

    /// One run, in this process: prints one line, `RESULT key=value ...`.
    fn child(mode: Mode, n: usize) {
        if matches!(mode, Mode::Events | Mode::EventsUnforgeable) {
            child_events(mode, n);
            return;
        }
        let mut context = Context::default();
        install_world(&mut context, PAGE_WORLD);
        let prototype = JsObject::with_object_proto(context.intrinsics());
        set_world_prototype(&mut context, NODE_ID, &prototype);
        set_world_prototype(&mut context, DOCUMENT_ID, &prototype);
        force_collect();
        let start = snapshot();

        let wall = Instant::now();
        let document = build(&mut context, mode, n);
        let tree_ms = wall.elapsed().as_secs_f64() * 1000.0;
        let tree = snapshot();

        // The wrappers that a runtime that has `*mut JSObject` as the object itself would make,
        // and then with the stand-in's boxes. Each is held outside the collector, in a vector of
        // 8 bytes for each, which `held` tells the parent to take off the resident memory. The
        // vector is reserved before the snapshot, so `malloc` counts it in the baseline.
        let mut held: u64 = 0;
        let mut objects: Vec<JsObject> = Vec::new();
        let mut boxes: Vec<Gc<BoxLike>> = Vec::new();
        let extra_start = if matches!(mode, Mode::Objects | Mode::Boxed) {
            held = 8;
            if mode == Mode::Objects {
                objects.reserve_exact(n);
            } else {
                boxes.reserve_exact(n);
            }
            let before = snapshot();
            let realm = context.realm().clone();
            let root: DomRoot<Node> = DomRoot::from_ref(&document.node);
            let mut i = 0;
            walk(root, |node| {
                let object = JsObject::from_proto_and_data(
                    prototype.clone(),
                    WrapperLike {
                        _base: Dom::from_ref(node),
                        _realm: realm.clone(),
                        _world: 0,
                    },
                );
                if i % 10 == 0 {
                    object
                        .set(
                            js_string!("expando"),
                            JsValue::from(i as i32),
                            false,
                            &mut context,
                        )
                        .expect("set");
                }
                i += 1;
                if mode == Mode::Objects {
                    objects.push(object);
                } else {
                    boxes.push(object_box(&object, &realm));
                }
            });
            assert_eq!(i, n, "the walk visits every node");
            Some(before)
        } else {
            None
        };
        let built = snapshot();
        let live_before = live_objects().unwrap_or(0);
        let wrappers_before = live_wrappers().unwrap_or(0);

        let mut pauses = Vec::new();
        for _ in 0..5 {
            pauses.push(pause());
        }
        let after = snapshot();

        // Drop the tree and everything that holds it, and collect: it frees everything.
        drop(objects);
        drop(boxes);
        TABLE.with(|table| table.borrow_mut().clear());
        drop(document);
        let free_ms = pause();
        let left = snapshot();
        let live_after = live_objects().unwrap_or(usize::MAX);
        let wrappers_after = live_wrappers().unwrap_or(usize::MAX);
        let allocations_after = control::live_allocations() as u64;

        // What is left in the heap is the context's own, and the prototype that this function
        // holds. It is dropped here, and the thread is shut down with the context.
        drop(prototype);
        // SAFETY: the tree, the wrappers and the tables of this thread are dropped above; the
        // context is handed over, and nothing else holds a handle.
        let report = unsafe { shut_down_thread(Some(context)) };

        let base = extra_start.unwrap_or(start);
        let signed = |a: u64, b: u64| a as i64 - b as i64;
        println!(
            "RESULT mode={} n={n} tree_ms={tree_ms:.1} rss_kib={} malloc_b={} gc_b={} gc_allocs={} \
             collections={} held={held} peak_kib={} pauses={} free_ms={free_ms:.2} \
             live_before={live_before} wrappers_before={wrappers_before} live_after={live_after} \
             wrappers_after={wrappers_after} allocations_left={} malloc_left_b={} \
             teardown_clean={} rss_after_kib={}",
            mode.name(),
            signed(built.rss_kib, base.rss_kib),
            signed(built.malloc_bytes, base.malloc_bytes),
            signed(built.gc_bytes, base.gc_bytes),
            signed(built.gc_allocations, base.gc_allocations),
            built.collections - start.collections,
            built.peak_kib.max(tree.peak_kib),
            pauses
                .iter()
                .map(|p| format!("{p:.3}"))
                .collect::<Vec<_>>()
                .join(","),
            signed(allocations_after, start.gc_allocations),
            signed(left.malloc_bytes, start.malloc_bytes),
            report.is_clean(),
            signed(after.rss_kib, base.rss_kib),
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

    fn run_child(mode: Mode, n: usize) -> (String, Run) {
        let exe = std::env::current_exe().expect("the path of this program");
        let output = Command::new(exe)
            .args(["--child", mode.name(), &n.to_string()])
            .output()
            .expect("the child starts");
        assert!(
            output.status.success(),
            "child {} {n} failed: {}",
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
        println!("Sizes (asserted when the program is built, issue 8):");
        println!(
            "  Dom<Node>                      {}",
            size_of::<Dom<Node>>()
        );
        println!(
            "  Option<Dom<Node>>              {}",
            size_of::<Option<Dom<Node>>>()
        );
        println!(
            "  DomRoot<Node>                  {}",
            size_of::<DomRoot<Node>>()
        );
        println!(
            "  Option<DomRoot<Node>>          {}",
            size_of::<Option<DomRoot<Node>>>()
        );
        println!(
            "  Dom<T>, T aligned to 16        {}",
            size_of::<Dom<Aligned16>>()
        );
        println!(
            "  Option<Dom<T>>, T aligned to 16 {}",
            size_of::<Option<Dom<Aligned16>>>()
        );
        println!("The model:");
        println!(
            "  Node                           {} (Servo's Node on SpiderMonkey: 136, tests/unit/script/size_of.rs)",
            size_of::<Node>()
        );
        println!(
            "  EventTarget                    {} (Servo's: 32)",
            size_of::<EventTarget>()
        );
        println!(
            "  Reflector                      {}",
            size_of::<Reflector>()
        );
        println!("  Document                       {}", size_of::<Document>());
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if args.first().map(String::as_str) == Some("--child") {
            child(Mode::parse(&args[1]), args[2].parse().expect("a size"));
            return;
        }
        let option = |name: &str| {
            args.iter()
                .position(|arg| arg == name)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        let sizes: Vec<usize> = option("--sizes")
            .unwrap_or_else(|| "10000,100000,1000000".to_owned())
            .split(',')
            .map(|size| size.parse().expect("a size"))
            .collect();
        let runs: usize = option("--runs").map_or(5, |r| r.parse().expect("a number of runs"));
        let modes: Vec<Mode> = option("--modes")
            .unwrap_or_else(|| "eager,none,lazy,objects,boxed".to_owned())
            .split(',')
            .map(Mode::parse)
            .collect();
        let raw = args.iter().any(|arg| arg == "--raw");

        println!(
            "dom_nodes: {} runs of each, each in a process of its own; {}, {} CPUs, {}",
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
            "| nodes | mode | pause, frees nothing, ms | tree freed, ms | build, ms | B per node, resident | B per node, malloc | B per node, collector | allocations per node | left behind after the tree is freed, B per node | peak resident, MiB |"
        );
        println!("| ---: | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |");
        for &n in &sizes {
            for &mode in &modes {
                let results: Vec<Run> = (0..runs)
                    .map(|_| {
                        let (line, run) = run_child(mode, n);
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
                        eprintln!("NOT CLEAN: {n} {}: {:?}", mode.name(), run.fields);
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
                // Bytes for each node. The resident figure is in KiB and has the vector that
                // holds the wrappers of `objects` and `boxed` (`held` bytes each) taken off.
                let per_node = |key: &str, scale: f64, held: bool| {
                    spread(
                        &results
                            .iter()
                            .map(|r| {
                                let taken = if held { r.number("held") } else { 0.0 };
                                (r.number(key) * scale / n as f64) - taken
                            })
                            .collect::<Vec<_>>(),
                    )
                };
                let resident = per_node("rss_kib", 1024.0, true);
                let left_behind = per_node("malloc_left_b", 1.0, false);
                let malloc = per_node("malloc_b", 1.0, false);
                let collector = per_node("gc_b", 1.0, false);
                let allocations = per_node("gc_allocs", 1.0, false);
                let peak = spread(
                    &results
                        .iter()
                        .map(|r| r.number("peak_kib") / 1024.0)
                        .collect::<Vec<_>>(),
                );
                println!(
                    "| {n} | {} | {pause_median:.2} [{pause_least:.2} to {pause_greatest:.2}] | {:.2} [{:.2} to {:.2}] | {:.0} | {:.1} [{:.1} to {:.1}] | {:.1} [{:.1} to {:.1}] | {:.1} | {:.2} | {:.1} | {:.0} |",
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
        println!();
        println!(
            "After each tree was dropped and collected, and again after `shut_down_thread`, no DOM object and no wrapper was alive in {} of {} runs.",
            sizes.len() * modes.len() * runs - failures,
            sizes.len() * modes.len() * runs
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
