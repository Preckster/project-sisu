// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Runs one JavaScript file on Boa and prints how long the whole file took.
//! The file reports its own per-kernel times through `print`.

use std::time::Instant;

use boa_engine::{Context, JsArgs, JsString, JsValue, NativeFunction, Source};

fn main() {
    let path = std::env::args().nth(1).expect("usage: bench <file.js>");
    let source = std::fs::read(&path).expect("cannot read the file");

    let mut context = Context::default();
    context
        .register_global_builtin_callable(
            JsString::from("print"),
            1,
            NativeFunction::from_fn_ptr(|_, args, context| {
                let text = args.get_or_undefined(0).to_string(context)?;
                println!("{}", text.to_std_string_escaped());
                Ok(JsValue::undefined())
            }),
        )
        .expect("cannot register print");

    let start = Instant::now();
    if let Err(error) = context.eval(Source::from_bytes(&source)) {
        eprintln!("uncaught: {error}");
        std::process::exit(1);
    }
    println!("BENCH wall {} ms", start.elapsed().as_millis());
}
