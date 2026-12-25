// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Runs a script file and prints its result and the time.
use boa_engine::{Context, Source};

fn main() {
    let path = std::env::args().nth(1).expect("a file");
    let text = std::fs::read(path).expect("readable");
    let mut context = Context::default();
    let start = std::time::Instant::now();
    let result = context.eval(Source::from_bytes(&text));
    let time = start.elapsed().as_millis();
    match result {
        Ok(value) => println!("{} {time} ms", value.display()),
        Err(error) => println!("threw {error} {time} ms"),
    }
}
