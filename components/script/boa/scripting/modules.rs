// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `LoadRequestedModules` and the linking after it, for Boa. The files of `scripting/` that fetch a module are
//! the same on both engines; SpiderMonkey walks the graph and calls HTML's `HostLoadImportedModule` for each
//! request, which this file does itself (see `js::modules` for why).

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;

use js::context::JSContext;
use js::jsapi::ModuleType;
use js::jsval::UndefinedValue;
use js::modules::RequestedModule;
use js::realm::CurrentRealm;
use net_traits::request::Referrer;

use crate::dom::bindings::error::{Error, ErrorToJsval};
use crate::dom::bindings::root::Dom;
use crate::dom::globalscope::GlobalScope;
use crate::realms::enter_auto_realm;
use crate::runtime::job_queue::MicrotaskRunnable;
use crate::runtime::script_runtime::IntroductionType;
use crate::scripting::import_map::{ImportMap, ReferringScript};
use crate::scripting::module_loading::{LoadState, module_type_allowed};
use crate::scripting::script_module::{ModuleTree, RethrowError, fetch_a_single_module_script};
use crate::url::ensure_blob_referenced_by_url_is_kept_alive;

/// The loading of one graph.
struct GraphLoad {
    state: Rc<LoadState>,
    /// The records whose requests were asked for: a cycle of imports ends at them.
    visited: RefCell<HashSet<*const ModuleTree>>,
    /// The fetches that have not answered, and one while the walk from the top goes on.
    pending: Cell<usize>,
    /// Whether the result is decided: [`settle`] runs once.
    settled: Cell<bool>,
    /// The requests that wait to be loaded, the next one last. A module that is in the module map already
    /// answers at once, so a walk that calls itself would be as deep as the graph.
    to_load: RefCell<Vec<(Rc<ModuleTree>, RequestedModule)>>,
    /// Whether [`load_requests`] is going through `to_load`.
    walking: Cell<bool>,
}

/// <https://tc39.es/ecma262/#sec-LoadRequestedModules> of the module script of `state`, then steps 6 and 7 of
/// <https://html.spec.whatwg.org/multipage/#fetch-the-descendants-of-and-link-a-module-script>.
pub(crate) fn load_requested_modules(cx: &mut CurrentRealm, state: Rc<LoadState>) {
    let Some(top) = state.module_script.borrow().clone() else {
        return;
    };
    let graph = Rc::new(GraphLoad {
        state,
        visited: RefCell::default(),
        pending: Cell::new(1),
        settled: Cell::new(false),
        to_load: RefCell::default(),
        walking: Cell::new(false),
    });
    load_requests(cx, &graph, top);
    one_answered(cx, &graph);
}

/// Whether the graph has its result already: a request of it failed, or the load was abandoned.
fn is_over(graph: &GraphLoad) -> bool {
    graph.settled.get() || graph.state.on_complete.borrow().is_none()
}

/// Takes one off the pending fetches, and links the graph after the last.
fn one_answered(cx: &mut CurrentRealm, graph: &GraphLoad) {
    graph.pending.set(graph.pending.get() - 1);
    if graph.pending.get() == 0 && !is_over(graph) {
        settle(cx, graph, Outcome::Loaded);
    }
}

/// Ends the load: with `error` as the error to rethrow (step 7.1), or with no module script (step 7.2).
fn fail(cx: &mut CurrentRealm, graph: &GraphLoad, error: Option<RethrowError>) {
    if is_over(graph) {
        return;
    }
    let outcome = match error {
        Some(error) => {
            if let Some(module_script) = graph.state.module_script.borrow().as_ref() {
                module_script.set_rethrow_error(cx.no_gc(), error.handle());
            }
            Outcome::Failed
        },
        None => Outcome::Nothing,
    };
    settle(cx, graph, outcome);
}

/// How the loading of a graph ended.
#[derive(Clone, Copy, MallocSizeOf)]
enum Outcome {
    /// Every record has its imports: the graph is linked.
    Loaded,
    /// The module script has its error to rethrow.
    Failed,
    /// There is no module script.
    Nothing,
}

/// Settles the loading. What follows runs in a microtask, as after SpiderMonkey's promise of
/// `LoadRequestedModules`: a graph that is all in the module map is loaded while the `<script>` element is still
/// being prepared, and the element is not yet in the document's lists then.
fn settle(cx: &mut CurrentRealm, graph: &GraphLoad, outcome: Outcome) {
    graph.settled.set(true);
    let global = GlobalScope::from_current_realm(cx);
    let finish = Finish {
        state: graph.state.clone(),
        global: Dom::from_ref(&*global),
        outcome,
    };
    global.enqueue_microtask(cx, Box::new(finish));
}

/// Steps 6 and 7 of fetching the descendants of a module script and linking it.
#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
struct Finish {
    #[conditional_malloc_size_of]
    state: Rc<LoadState>,
    global: Dom<GlobalScope>,
    #[no_trace]
    outcome: Outcome,
}

impl MicrotaskRunnable for Finish {
    fn handler(&self, cx: &mut JSContext) {
        // Both are gone if the load was abandoned.
        let Some(on_complete) = self.state.on_complete.borrow_mut().take() else {
            return;
        };
        let module_script = self.state.module_script.borrow_mut().take().unwrap();
        let mut realm = enter_auto_realm(cx, &*self.global);
        let cx = &mut realm.current_realm();
        match self.outcome {
            Outcome::Loaded => {
                // Step 6.1. Perform record.Link().
                let record = module_script.record().unwrap();
                if js::modules::link(cx, &record).is_err() {
                    let exception = RethrowError::from_pending_exception(cx);
                    module_script.set_rethrow_error(cx.no_gc(), exception.handle());
                }
                // Step 6.2. Run onComplete given moduleScript.
                on_complete(cx, Some(module_script));
            },
            Outcome::Failed => on_complete(cx, Some(module_script)),
            Outcome::Nothing => on_complete(cx, None),
        }
    }
}

fn fail_with(cx: &mut CurrentRealm, graph: &GraphLoad, global: &GlobalScope, error: Error) {
    rooted!(&in(cx) let mut exception = UndefinedValue());
    error.to_jsval(cx, global, exception.handle_mut());
    let error = RethrowError::new(js::jsapi::Heap::boxed(exception.get()));
    fail(cx, graph, Some(error));
}

/// Loads what each request of `module` stands for, depth first.
fn load_requests(cx: &mut CurrentRealm, graph: &Rc<GraphLoad>, module: Rc<ModuleTree>) {
    let Some(record) = module.record() else {
        return;
    };
    if !graph.visited.borrow_mut().insert(Rc::as_ptr(&module)) {
        return;
    }
    graph.to_load.borrow_mut().extend(
        record
            .requests()
            .into_iter()
            .rev()
            .map(|request| (module.clone(), request)),
    );
    // A walk further up the stack goes on with them. It holds one of `pending` until it has ended.
    if graph.walking.replace(true) {
        return;
    }
    while !is_over(graph) {
        let Some((referrer, request)) = graph.to_load.borrow_mut().pop() else {
            break;
        };
        load_one(cx, graph, &referrer, request);
    }
    graph.walking.set(false);
}

/// <https://html.spec.whatwg.org/multipage/#hostloadimportedmodule> for `request` of `referrer`.
fn load_one(
    cx: &mut CurrentRealm,
    graph: &Rc<GraphLoad>,
    referrer: &Rc<ModuleTree>,
    request: RequestedModule,
) {
    let global = GlobalScope::from_current_realm(cx);
    let base_script = referrer.base_script();
    let referencing = base_script.as_deref().map(|script| ReferringScript {
        script,
        settings_object: global.clone(),
    });

    // Steps 7.1.4 and 7.1.5.
    let module_type = match request.module_type.as_deref() {
        None => ModuleType::JavaScript,
        Some("json") => ModuleType::JSON,
        Some("css") => ModuleType::CSS,
        Some("text") => ModuleType::Text,
        Some(_) => ModuleType::Unknown,
    };
    if !module_type_allowed(&global, module_type) {
        let error = Error::Type(c"Found invalid module type attribute".to_owned());
        return fail_with(cx, graph, &global, error);
    }

    // Steps 8 and 9.
    let specifier = request.specifier.clone();
    let url = match ImportMap::resolve_module_specifier(&global, referencing.as_ref(), specifier) {
        Ok(url) => ensure_blob_referenced_by_url_is_kept_alive(&global, url),
        Err(error) => return fail_with(cx, graph, &global, error),
    };

    // Steps 4 to 6 and 10.
    let (base_url, options) = match &referencing {
        Some(referencing) => (
            Some(referencing.script.base_url.clone()),
            referencing.script.options.clone(),
        ),
        None => (None, Default::default()),
    };
    let fetch_options = options.descendant_fetch_options(&url.url(), &global);
    let fetch_referrer = base_url.map_or_else(|| global.get_referrer(), Referrer::ReferrerUrl);

    let destination = graph.state.destination;
    let fetch_client = graph.state.fetch_client.clone();
    graph.pending.set(graph.pending.get() + 1);
    let graph = graph.clone();
    let referrer = referrer.clone();
    let on_complete = move |cx: &mut JSContext, module: Option<Rc<ModuleTree>>| {
        let mut realm = CurrentRealm::assert(cx);
        let cx = &mut realm;
        if !is_over(&graph) {
            match module {
                None => fail(cx, &graph, None),
                Some(module) => {
                    if let Some(error) = module.parse_error() {
                        fail(cx, &graph, Some(error));
                    } else {
                        referrer
                            .record()
                            .unwrap()
                            .set_imported(&request, &module.record().unwrap());
                        load_requests(cx, &graph, module);
                    }
                },
            }
        }
        one_answered(cx, &graph);
    };

    // Steps 11 to 14. The imported module has the destination and the fetch client of the graph.
    fetch_a_single_module_script(
        cx,
        url,
        fetch_client,
        &global,
        destination,
        fetch_options,
        fetch_referrer,
        Some(module_type),
        false,
        Some(IntroductionType::IMPORTED_MODULE),
        on_complete,
    );
}
