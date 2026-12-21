// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Boa, as the workspace pins it (the fork, with the features of decision record 0003).

use std::time::Instant;

use boa_engine::{Context, Script, Source};

use crate::{Config, Kind, Outcome};

pub const NAME: &str = "boa";
/// Boa has no compiler, so `--no-jit` changes nothing.
pub const HAS_JIT: bool = false;

pub struct Engine {
    context: Context,
    loop_limit: u64,
}

impl Engine {
    /// The limits of the next files are the configured ones divided by `divisor`.
    pub fn set_limit_divisor(&mut self, divisor: u64) {
        self.context
            .runtime_limits_mut()
            .set_loop_iteration_limit(self.loop_limit / divisor);
    }

    pub fn eval(&mut self, _name: &str, source: &str, want_value: bool) -> Outcome {
        let started = Instant::now();
        let parsed = Script::parse(
            Source::from_bytes(source.as_bytes()),
            None,
            &mut self.context,
        );
        let parse = started.elapsed();
        let script = match parsed {
            Ok(script) => script,
            Err(error) => {
                return Outcome {
                    kind: Kind::Threw,
                    total: started.elapsed(),
                    parse: Some(parse),
                    text: error.to_string(),
                };
            },
        };
        let result = script.evaluate(&mut self.context);
        // The promise jobs the file left are part of running it.
        let jobs = self.context.run_jobs();
        let total = started.elapsed();
        match result.and_then(|value| jobs.map(|()| value)) {
            Ok(value) => Outcome {
                kind: Kind::Ok,
                total,
                parse: Some(parse),
                text: if want_value {
                    value
                        .to_string(&mut self.context)
                        .map(|text| text.to_std_string_escaped())
                        .unwrap_or_default()
                } else {
                    String::new()
                },
            },
            Err(error) => {
                let text = error.to_string();
                let kind = if text.contains("RuntimeLimitError") {
                    Kind::Aborted
                } else {
                    Kind::Threw
                };
                Outcome {
                    kind,
                    total,
                    parse: Some(parse),
                    text,
                }
            },
        }
    }
}

pub fn run(config: &Config, work: impl FnOnce(&mut Engine)) {
    let mut context = Context::default();
    context
        .runtime_limits_mut()
        .set_loop_iteration_limit(config.loop_limit);
    if let Some(limit) = config.recursion_limit {
        context.runtime_limits_mut().set_recursion_limit(limit);
    }
    if let Some(limit) = config.stack_limit {
        context.runtime_limits_mut().set_stack_size_limit(limit);
    }
    work(&mut Engine {
        context,
        loop_limit: config.loop_limit,
    });
}
