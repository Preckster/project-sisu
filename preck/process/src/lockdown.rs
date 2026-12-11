// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::io;
use std::process::{Child, Command};
use std::sync::Arc;

use crate::kind::ChildKind;

/// The hook where a lockdown is applied to a child before any page data reaches it.
///
/// A lockdown is made of three parts, because no system confines a process from one side only:
/// what the launcher can do to a child from outside (a restricted token and a job object on
/// Windows, namespaces and a cgroup on Linux), and what the child can only do to itself (a system
/// call filter). All three run only for a child that is to be locked down, and the launcher sends
/// that child nothing until all three have returned (the crate documentation gives the order).
///
/// A hook that fails stops the start: the child is ended, and the failure is the error of
/// [`Launcher::spawn`](crate::Launcher::spawn), with the reason in its message. Every method has a
/// default that does nothing, so that the lockdown of one system implements what it needs.
pub trait Lockdown: Send + Sync {
    /// In the launcher, before the child is started: change how it is started.
    fn prepare(&self, kind: ChildKind, command: &mut Command) -> io::Result<()> {
        let _ = (kind, command);
        Ok(())
    }

    /// In the launcher, as soon as the child exists and before it is told anything: put the
    /// child under the limits that only the launcher can set.
    fn adopt(&self, kind: ChildKind, child: &Child) -> io::Result<()> {
        let _ = (kind, child);
        Ok(())
    }

    /// In the child, before it receives any channel, option or preference: confine this process.
    /// It is called by [`enter`](crate::enter), so a child that skips `enter` is not confined. For
    /// that reason what only the child can do belongs here, and what must hold whatever the child
    /// does belongs in [`adopt`](Lockdown::adopt).
    fn enter(&self, kind: ChildKind) -> io::Result<()> {
        let _ = kind;
        Ok(())
    }
}

/// The lockdown that this build has for this system, if it has one.
///
/// * **Linux on x86-64 and aarch64:** the test lockdown of issue #92 ([`LinuxLockdown`]). It bans
///   new machine code, unless the build says that its engine makes machine code at run time (the
///   crate's feature `engine-makes-machine-code`, which Servo's `js_jit` turns on).
/// * **Windows:** the test token of issue #91 ([`WindowsTestToken`](crate::WindowsTestToken)):
///   a child at low integrity, which cannot open the first process with any right that acts on
///   it. It is a test tool; the Windows lockdown is issue #96.
/// * **Elsewhere:** none yet, so a child that is asked to be locked down is not started, with a
///   message that says so.
pub fn lockdown_for_this_system() -> Option<Arc<dyn Lockdown>> {
    #[cfg(all(
        target_os = "linux",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ))]
    {
        Some(Arc::new(
            crate::linux::LinuxLockdown::new()
                .forbid_new_machine_code(!cfg!(feature = "engine-makes-machine-code")),
        ))
    }
    #[cfg(windows)]
    {
        Some(Arc::new(crate::windows::WindowsTestToken))
    }
    #[cfg(not(any(
        windows,
        all(
            target_os = "linux",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    )))]
    {
        None
    }
}
