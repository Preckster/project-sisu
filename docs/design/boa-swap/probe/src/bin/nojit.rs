// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Probe: do Boa and Wasmtime's interpreter run in a process that is forbidden
//! to create new machine code, and can JavaScript and Wasm call each other?
//!
//! On Linux the ban is `prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN)`: from then
//! on the kernel refuses to map memory that is writable and executable, and
//! refuses to make existing memory executable. Run with `plain` as the first
//! argument to skip the ban and see the difference.
//!
//! Every check prints PASS or FAIL; the process exits non-zero on any FAIL.

use std::cell::RefCell;

use boa_engine::{Context, JsArgs, JsObject, JsResult, JsString, JsValue, NativeFunction, Source};
use wasmtime::{Caller, Config, Engine, Linker, Module, Store, TypedFunc};

const PR_SET_MDWE: libc::c_int = 65;
const PR_GET_MDWE: libc::c_int = 66;
const PR_MDWE_REFUSE_EXEC_GAIN: libc::c_ulong = 1;

const WAT: &str = r#"
(module
  (import "env" "js_double" (func $js_double (param i32) (result i32)))
  (func $fib (export "fib") (param i32) (result i32)
    (if (result i32) (i32.lt_s (local.get 0) (i32.const 2))
      (then (local.get 0))
      (else (i32.add (call $fib (i32.sub (local.get 0) (i32.const 1)))
                     (call $fib (i32.sub (local.get 0) (i32.const 2)))))))
  (func (export "double_then_add") (param i32 i32) (result i32)
    (i32.add (call $js_double (local.get 0)) (local.get 1))))
"#;

/// What Wasm's host functions can reach.
struct Host {
    /// The JavaScript context of the call in progress. Null outside a call.
    context: *mut Context,
    /// The JavaScript function behind the import `env.js_double`.
    js_double: Option<JsObject>,
}

struct Wasm {
    store: Store<Host>,
    fib: TypedFunc<i32, i32>,
    double_then_add: TypedFunc<(i32, i32), i32>,
}

thread_local! {
    static WASM: RefCell<Option<Wasm>> = const { RefCell::new(None) };
}

struct Report {
    failures: usize,
    count: usize,
}

impl Report {
    fn check(&mut self, name: &str, ok: bool) {
        self.count += 1;
        if !ok {
            self.failures += 1;
        }
        println!(
            "{} {:2}. {name}",
            if ok { "PASS" } else { "FAIL" },
            self.count
        );
    }
}

/// Tries to obtain executable memory the two ways a JIT compiler does.
fn can_make_code() -> (bool, bool) {
    unsafe {
        let len = 4096;
        let flags = libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
        let rwx = libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
            flags,
            -1,
            0,
        );
        let rwx_ok = rwx != libc::MAP_FAILED;
        if rwx_ok {
            libc::munmap(rwx, len);
        }
        let rw = libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            flags,
            -1,
            0,
        );
        assert_ne!(rw, libc::MAP_FAILED);
        let flip_ok = libc::mprotect(rw, len, libc::PROT_READ | libc::PROT_EXEC) == 0;
        libc::munmap(rw, len);
        (rwx_ok, flip_ok)
    }
}

fn build_wasm(target: Option<&str>) -> wasmtime::Result<Wasm> {
    let mut config = Config::new();
    if let Some(target) = target {
        config.target(target)?;
    }
    let engine = Engine::new(&config)?;
    let module = Module::new(&engine, WAT)?;
    let mut linker = Linker::<Host>::new(&engine);
    linker.func_wrap(
        "env",
        "js_double",
        |caller: Caller<'_, Host>, x: i32| -> i32 {
            let host = caller.data();
            let function = host.js_double.clone().expect("js_double is not set");
            // The JavaScript call that entered Wasm lent us its context.
            let context = unsafe {
                host.context
                    .as_mut()
                    .expect("no JavaScript call in progress")
            };
            let result = function
                .call(&JsValue::undefined(), &[JsValue::from(x)], context)
                .expect("js_double threw");
            result
                .to_i32(context)
                .expect("js_double did not return a number")
        },
    )?;
    let mut store = Store::new(
        &engine,
        Host {
            context: std::ptr::null_mut(),
            js_double: None,
        },
    );
    let instance = linker.instantiate(&mut store, &module)?;
    let fib = instance.get_typed_func::<i32, i32>(&mut store, "fib")?;
    let double_then_add =
        instance.get_typed_func::<(i32, i32), i32>(&mut store, "double_then_add")?;
    Ok(Wasm {
        store,
        fib,
        double_then_add,
    })
}

/// `wasmDoubleThenAdd(a, b)`: JavaScript calls Wasm, which calls back into JavaScript.
fn wasm_double_then_add(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let a = args.get_or_undefined(0).to_i32(context)?;
    let b = args.get_or_undefined(1).to_i32(context)?;
    let mut wasm = WASM
        .with(|w| w.borrow_mut().take())
        .expect("Wasm is not set up");
    if wasm.store.data().js_double.is_none() {
        let function = context
            .global_object()
            .get(JsString::from("double"), context)?;
        wasm.store.data_mut().js_double = function.as_object();
    }
    wasm.store.data_mut().context = std::ptr::from_mut(context);
    let result = wasm.double_then_add.call(&mut wasm.store, (a, b));
    wasm.store.data_mut().context = std::ptr::null_mut();
    WASM.with(|w| *w.borrow_mut() = Some(wasm));
    Ok(JsValue::from(result.expect("Wasm trapped")))
}

fn main() {
    let ban = std::env::args().nth(1).as_deref() != Some("plain");
    let mut report = Report {
        failures: 0,
        count: 0,
    };

    if ban {
        let set = unsafe { libc::prctl(PR_SET_MDWE, PR_MDWE_REFUSE_EXEC_GAIN, 0, 0, 0) };
        let get = unsafe { libc::prctl(PR_GET_MDWE, 0, 0, 0, 0) };
        report.check(
            "the kernel accepted the ban on new executable memory",
            set == 0 && get == 1,
        );
        let (rwx, flip) = can_make_code();
        report.check("writable and executable memory is refused", !rwx);
        report.check("making written memory executable is refused", !flip);
    } else {
        let (rwx, flip) = can_make_code();
        println!(
            "no ban: writable+executable mapping allowed: {rwx}; write-then-execute allowed: {flip}"
        );
    }

    // JavaScript on Boa: closures, a regular expression, typed arrays, JSON and a promise job.
    let context = &mut Context::default();
    let script = r#"
        var calls = 0;
        function double(x) { calls++; return x * 2; }
        var words = "the quick brown fox".split(" ").map(function (w) { return w.length; });
        var digits = /(\d+)-(\d+)/.exec("range 10-32")[2];
        var bytes = new Uint8Array(1000); for (var i = 0; i < 1000; i++) bytes[i] = i;
        var later = 0; Promise.resolve(5).then(function (v) { later = v; });
        JSON.stringify({ words: words, digits: digits, sum: bytes.reduce(function (a, b) { return a + b; }, 0) });
    "#;
    let value = context
        .eval(Source::from_bytes(script))
        .expect("script failed");
    let text = value
        .to_string(context)
        .expect("string")
        .to_std_string_escaped();
    report.check(
        "Boa runs JavaScript, a regular expression included",
        text == r#"{"words":[3,5,5,3],"digits":"32","sum":124716}"#,
    );
    context.run_jobs().expect("jobs");
    let later = context.eval(Source::from_bytes("later")).expect("later");
    report.check("Boa runs a promise job", later.as_number() == Some(5.0));

    // Wasm on Wasmtime's interpreter, Pulley.
    match build_wasm(Some("pulley64")) {
        Ok(mut wasm) => {
            let fib = wasm.fib.call(&mut wasm.store, 20);
            report.check(
                "Wasmtime compiles a module to Pulley bytecode and interprets it",
                matches!(fib, Ok(6765)),
            );
            WASM.with(|w| *w.borrow_mut() = Some(wasm));
            context
                .register_global_builtin_callable(
                    JsString::from("wasmDoubleThenAdd"),
                    2,
                    NativeFunction::from_fn_ptr(wasm_double_then_add),
                )
                .expect("register");
            let value = context
                .eval(Source::from_bytes(
                    "[wasmDoubleThenAdd(20, 2), wasmDoubleThenAdd(1, 1), calls].join()",
                ))
                .expect("bridge script failed");
            let text = value
                .to_string(context)
                .expect("string")
                .to_std_string_escaped();
            report.check(
                "JavaScript calls Wasm, and Wasm calls back into JavaScript",
                text == "42,3,2",
            );
        },
        Err(error) => {
            println!("     Pulley failed: {error:?}");
            report.check(
                "Wasmtime compiles a module to Pulley bytecode and interprets it",
                false,
            );
        },
    }

    // Wasm compiled to machine code by Cranelift: needs executable memory.
    let native = build_wasm(None).and_then(|mut wasm| wasm.fib.call(&mut wasm.store, 20));
    match (&native, ban) {
        (Err(error), true) => {
            println!(
                "     Cranelift to machine code, as expected, failed: {}",
                format!("{error:?}").lines().next().unwrap_or("")
            );
            report.check(
                "Wasmtime's machine-code compiler is refused under the ban",
                true,
            );
        },
        (Ok(_), true) => report.check(
            "Wasmtime's machine-code compiler is refused under the ban",
            false,
        ),
        (Ok(value), false) => report.check(
            "without the ban, Cranelift machine code runs",
            *value == 6765,
        ),
        (Err(error), false) => {
            println!("     unexpected: {error:?}");
            report.check("without the ban, Cranelift machine code runs", false);
        },
    }

    println!("\n{} checks, {} failed.", report.count, report.failures);
    std::process::exit(i32::from(report.failures != 0));
}
