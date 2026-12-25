/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![allow(unused_imports)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use background_hang_monitor_api::{
    BackgroundHangMonitorControlMsg, BackgroundHangMonitorExitSignal, HangAlert, HangAnnotation,
    MonitoredComponentId, MonitoredComponentType, ScriptHangAnnotation,
};
use servo_background_hang_monitor::{EXIT_COMPONENT_WAIT, HangMonitorRegister};
use servo_base::generic_channel;
use servo_base::id::{ScriptEventLoopId, TEST_SCRIPT_EVENT_LOOP_ID};

static SERIAL: Mutex<()> = Mutex::new(());

#[test]
fn test_hang_monitoring() {
    let _lock = SERIAL.lock().unwrap();

    let (background_hang_monitor_ipc_sender, background_hang_monitor_receiver) =
        generic_channel::channel().expect("ipc channel failure");
    let (_sampler_sender, sampler_receiver) =
        generic_channel::channel().expect("ipc channel failure");

    let (background_hang_monitor_register, join_handle) =
        HangMonitorRegister::init(background_hang_monitor_ipc_sender, sampler_receiver, true);

    struct BHMExitSignal;

    impl BackgroundHangMonitorExitSignal for BHMExitSignal {
        fn signal_to_exit(&self) {}
    }

    let background_hang_monitor = background_hang_monitor_register.register_component(
        MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script),
        Duration::from_millis(10),
        Duration::from_millis(1000),
        Box::new(BHMExitSignal),
    );

    // Start an activity.
    let hang_annotation = HangAnnotation::Script(ScriptHangAnnotation::SpawnPipeline);
    background_hang_monitor.notify_activity(hang_annotation);

    // Sleep until the "transient" timeout has been reached.
    thread::sleep(Duration::from_millis(10));

    // Check for a transient hang alert.
    match background_hang_monitor_receiver.recv().unwrap() {
        HangAlert::Transient(component_id, _annotation) => {
            let expected =
                MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script);
            assert_eq!(expected, component_id);
        },
        _ => unreachable!(),
    }

    // Sleep until the "permanent" timeout has been reached.
    thread::sleep(Duration::from_millis(1000));

    // Check for a permanent hang alert.
    match background_hang_monitor_receiver.recv().unwrap() {
        HangAlert::Permanent(component_id, _annotation, _profile) => {
            let expected =
                MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script);
            assert_eq!(expected, component_id);
        },
        _ => unreachable!(),
    }

    // Now the component is not hanging anymore.
    background_hang_monitor.notify_activity(hang_annotation);
    assert!(background_hang_monitor_receiver.try_recv().is_err());

    // Sleep for a while.
    thread::sleep(Duration::from_millis(10));

    // Check for a transient hang alert.
    match background_hang_monitor_receiver.recv().unwrap() {
        HangAlert::Transient(component_id, _annotation) => {
            let expected =
                MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script);
            assert_eq!(expected, component_id);
        },
        _ => unreachable!(),
    }

    // Now the component is waiting for a new task.
    background_hang_monitor.notify_wait();

    // Sleep for a while.
    thread::sleep(Duration::from_millis(100));

    // The component is still waiting, but not hanging.
    assert!(background_hang_monitor_receiver.try_recv().is_err());

    // New task handling starts.
    background_hang_monitor.notify_activity(hang_annotation);

    // Sleep for a while.
    thread::sleep(Duration::from_millis(10));

    // We're getting new hang alerts for the latest task.
    match background_hang_monitor_receiver.recv().unwrap() {
        HangAlert::Transient(component_id, _annotation) => {
            let expected =
                MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script);
            assert_eq!(expected, component_id);
        },
        _ => unreachable!(),
    }

    // No new alert yet
    assert!(background_hang_monitor_receiver.try_recv().is_err());

    // Shut-down the hang monitor
    drop(background_hang_monitor_register);
    drop(background_hang_monitor);

    // Sleep until the "max-timeout" has been reached.
    thread::sleep(Duration::from_millis(1000));

    // Still no new alerts because the hang monitor has shut-down already.
    assert!(background_hang_monitor_receiver.try_recv().is_err());

    // Join on the worker thread(channels are dropped above).
    join_handle
        .join()
        .expect("Failed to join on the BHM worker thread");
}

#[test]
// https://github.com/servo/servo/issues/28270
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn test_hang_monitoring_unregister() {
    let _lock = SERIAL.lock().unwrap();

    let (background_hang_monitor_ipc_sender, background_hang_monitor_receiver) =
        generic_channel::channel().expect("ipc channel failure");
    let (_sampler_sender, sampler_receiver) =
        generic_channel::channel().expect("ipc channel failure");

    let (background_hang_monitor_register, join_handle) =
        HangMonitorRegister::init(background_hang_monitor_ipc_sender, sampler_receiver, true);

    struct BHMExitSignal;

    impl BackgroundHangMonitorExitSignal for BHMExitSignal {
        fn signal_to_exit(&self) {}
    }

    let background_hang_monitor = background_hang_monitor_register.register_component(
        MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script),
        Duration::from_millis(10),
        Duration::from_millis(1000),
        Box::new(BHMExitSignal),
    );

    // Start an activity.
    let hang_annotation = HangAnnotation::Script(ScriptHangAnnotation::SpawnPipeline);
    background_hang_monitor.notify_activity(hang_annotation);

    // Unregister the component.
    background_hang_monitor.unregister();

    // Sleep until the "transient" timeout has been reached.
    thread::sleep(Duration::from_millis(10));

    // No new alert yet
    assert!(background_hang_monitor_receiver.try_recv().is_err());

    // Drop the channels and join on the worker thread.
    drop(background_hang_monitor);
    drop(background_hang_monitor_register);
    join_handle
        .join()
        .expect("Failed to join on the BHM worker thread");
}

// Perform two certain steps in `test_hang_monitoring_exit_signal_inner` in
// different orders to check for the race condition that
// caused <https://github.com/servo/servo/issues/28270> and
// <https://github.com/servo/servo/issues/27191>.
#[test]
fn test_hang_monitoring_exit_signal1() {
    test_hang_monitoring_exit_signal_inner(|e1, e2| {
        e1();
        thread::sleep(Duration::from_millis(100));
        e2();
    });
}

#[test]
fn test_hang_monitoring_exit_signal2() {
    test_hang_monitoring_exit_signal_inner(|e1, e2| {
        e1();
        e2();
    });
}

#[test]
fn test_hang_monitoring_exit_signal3() {
    test_hang_monitoring_exit_signal_inner(|e1, e2| {
        e2();
        e1();
    });
}

#[test]
fn test_hang_monitoring_exit_signal4() {
    test_hang_monitoring_exit_signal_inner(|e1, e2| {
        e2();
        thread::sleep(Duration::from_millis(100));
        e1();
    });
}

fn test_hang_monitoring_exit_signal_inner(op_order: fn(&mut dyn FnMut(), &mut dyn FnMut())) {
    let _lock = SERIAL.lock().unwrap();

    let (background_hang_monitor_ipc_sender, _background_hang_monitor_receiver) =
        generic_channel::channel().expect("ipc channel failure");
    let (control_sender, control_receiver) =
        generic_channel::channel().expect("ipc channel failure");

    struct BHMExitSignal {
        closing: Arc<AtomicBool>,
    }

    impl BackgroundHangMonitorExitSignal for BHMExitSignal {
        fn signal_to_exit(&self) {
            self.closing.store(true, Ordering::SeqCst);
        }
    }

    let closing = Arc::new(AtomicBool::new(false));
    let mut signal = Some(Box::new(BHMExitSignal {
        closing: closing.clone(),
    }));

    // Init a worker, without active monitoring.
    let (background_hang_monitor_register, join_handle) =
        HangMonitorRegister::init(background_hang_monitor_ipc_sender, control_receiver, false);

    let mut background_hang_monitor = None;

    // `op_order` determines the order in which these two closures are
    // executed.
    op_order(
        &mut || {
            // Register a component.
            background_hang_monitor = Some(background_hang_monitor_register.register_component(
                MonitoredComponentId(TEST_SCRIPT_EVENT_LOOP_ID, MonitoredComponentType::Script),
                Duration::from_millis(10),
                Duration::from_millis(1000),
                signal.take().unwrap(),
            ));
        },
        &mut || {
            // Send the exit message.
            control_sender
                .send(BackgroundHangMonitorControlMsg::Exit)
                .unwrap();
        },
    );

    // Assert we get the exit signal.
    while !closing.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(10));
    }

    // Drop the channels and join on the worker thread.
    drop(background_hang_monitor);
    drop(background_hang_monitor_register);
    join_handle
        .join()
        .expect("Failed to join on the BHM worker thread");
}

/// One component is told to exit (issue #855): it is signalled after a wait, also if it registers only after
/// the message, and not at all if it ends by itself in that time.
#[test]
fn test_hang_monitoring_exit_component() {
    let _lock = SERIAL.lock().unwrap();

    struct BHMExitSignal(Arc<AtomicBool>);

    impl BackgroundHangMonitorExitSignal for BHMExitSignal {
        fn signal_to_exit(&self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let (alert_sender, _alert_receiver) = generic_channel::channel().expect("ipc channel failure");
    let (control_sender, control_receiver) =
        generic_channel::channel().expect("ipc channel failure");
    // Without active monitoring, so that only the wait itself wakes the monitor.
    let (register, join_handle) = HangMonitorRegister::init(alert_sender, control_receiver, false);

    let id = || MonitoredComponentId(ScriptEventLoopId::new(), MonitoredComponentType::Script);
    let component = |id: &MonitoredComponentId| {
        let signalled = Arc::new(AtomicBool::new(false));
        let component = register.register_component(
            id.clone(),
            Duration::from_millis(10),
            Duration::from_millis(1000),
            Box::new(BHMExitSignal(signalled.clone())),
        );
        (component, signalled)
    };
    let exit = |id: &MonitoredComponentId| {
        control_sender
            .send(BackgroundHangMonitorControlMsg::ExitComponent(id.clone()))
            .unwrap();
    };

    let (hanging_id, ending_id, late_id) = (id(), id(), id());
    let (hanging, hanging_signalled) = component(&hanging_id);
    let (ending, ending_signalled) = component(&ending_id);
    exit(&hanging_id);
    exit(&ending_id);
    exit(&late_id);
    // A fixed time, so that a wait that is too short shows here.
    thread::sleep(Duration::from_secs(1));
    let (late, late_signalled) = component(&late_id);
    assert!(
        !hanging_signalled.load(Ordering::SeqCst),
        "signalled without a wait"
    );

    // One ends by itself. A new one of the same name shows that nothing is left of the message.
    ending.unregister();
    let (again, again_signalled) = component(&ending_id);

    thread::sleep(EXIT_COMPONENT_WAIT);
    assert!(hanging_signalled.load(Ordering::SeqCst));
    assert!(late_signalled.load(Ordering::SeqCst));
    assert!(!ending_signalled.load(Ordering::SeqCst));
    assert!(!again_signalled.load(Ordering::SeqCst));

    // One that is still there is signalled again.
    hanging_signalled.store(false, Ordering::SeqCst);
    thread::sleep(Duration::from_secs(2));
    assert!(
        hanging_signalled.load(Ordering::SeqCst),
        "signalled only once"
    );

    for component in [hanging, late, again] {
        component.unregister();
    }
    drop(ending);
    drop(register);
    join_handle
        .join()
        .expect("Failed to join on the BHM worker thread");
}
