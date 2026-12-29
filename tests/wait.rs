// Note: This test changes the signal handling of the whole process, so it must stay the only test
// in this file. Each file in `tests/` runs as its own process. It is limited to platforms where the
// signal number below is known.
#![cfg(any(target_os = "linux", target_os = "macos"))]

use easy_cmd::{AsCommand, Error};
use std::ffi::c_int;

/// Signal number of `SIGCHLD`.
const SIGCHLD: c_int = if cfg!(target_os = "macos") { 20 } else { 17 };

/// Signal disposition that ignores a signal.
const SIG_IGN: usize = 1;

unsafe extern "C" {
    /// Sets the disposition of a signal. This is the C standard library function.
    fn signal(signum: c_int, handler: usize) -> usize;
}

#[test]
fn test_wait_failure_is_not_spawn_error() {
    // Ignore `SIGCHLD`, so that children are reaped automatically and waiting on them fails with
    // `ECHILD`.
    //
    // SAFETY: `signal` is called with a valid signal number and `SIG_IGN`, so no handler is run.
    unsafe { signal(SIGCHLD, SIG_IGN) };

    // The program starts, but waiting on it fails.
    let err = "true".run().unwrap_err();
    assert!(matches!(err, Error::Wait { .. }), "{err:?}");
    let err = "true".run_and_capture().unwrap_err();
    assert!(matches!(err, Error::Wait { .. }), "{err:?}");
    let err = "true".run_and_capture_all().unwrap_err();
    assert!(matches!(err, Error::Wait { .. }), "{err:?}");

    // A program that cannot be started is still a spawn error.
    let err = "easy_cmd_no_such_program_xyz"
        .run_and_capture_all()
        .unwrap_err();
    assert!(matches!(err, Error::Spawn { .. }), "{err:?}");
}
