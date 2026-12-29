// Note: These tests rely on Unix tools (`sh`, `cat`, `printf`, `pwd`, `true`, `false`).
#![cfg(unix)]

use easy_cmd::{AsCommand, Error, run_and_capture_all_command, run_and_capture_all_command_in_dir};
use std::env;
use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};

/// Path to this crate's `Cargo.toml`.
const MANIFEST: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");

/// Command that reads this crate's `Cargo.toml` through a custom `stdin`.
struct CatManifest;

impl AsCommand for CatManifest {
    fn as_command(&self) -> Result<Command, Error> {
        let mut command = Command::new("cat");
        command.stdin(File::open(MANIFEST).unwrap());
        Ok(command)
    }
}

#[test]
fn test_run_and_capture_all_captures_both_streams() {
    let out = "sh -c 'echo out; echo err >&2'"
        .run_and_capture_all()
        .unwrap();
    assert_eq!(out.stdout, "out");
    assert_eq!(out.stderr, "err");
}

#[test]
fn test_run_and_capture_all_empty_output() {
    let out = "true".run_and_capture_all().unwrap();
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr, "");
}

#[test]
fn test_run_and_capture_all_strips_trailing_newlines_only() {
    let out =
        run_and_capture_all_command("sh -c 'printf \"a \\n b\\n\\n\"; printf \"c\\r\\n\" >&2'")
            .unwrap();
    assert_eq!(out.stdout, "a \n b");
    assert_eq!(out.stderr, "c");
}

#[test]
fn test_run_and_capture_all_closes_stdin() {
    assert_eq!("cat".run_and_capture_all().unwrap().stdout, "");
}

#[test]
fn test_run_and_capture_all_accepts_slices() {
    let out = run_and_capture_all_command(&["echo", "a b"]).unwrap();
    assert_eq!(out.stdout, "a b");
}

#[test]
fn test_run_and_capture_all_fails_on_non_zero_exit() {
    assert!(matches!(
        "false".run_and_capture_all(),
        Err(Error::Failed { .. })
    ));
}

#[test]
fn test_run_and_capture_all_failed_carries_streams_and_status() {
    let err = "sh -c 'echo out; echo err >&2; exit 3'"
        .run_and_capture_all()
        .unwrap_err();
    match err {
        Error::Failed {
            command,
            status,
            stdout,
            stderr,
        } => {
            assert!(command.contains("exit 3"));
            assert_eq!(status.code(), Some(3));
            assert_eq!(stdout.as_deref(), Some("out"));
            assert_eq!(stderr.as_deref(), Some("err"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn test_run_and_capture_all_failed_decodes_invalid_utf8_lossily() {
    let err = ["sh", "-c", "printf '\\377' >&2; exit 1"]
        .run_and_capture_all()
        .unwrap_err();
    match err {
        Error::Failed { stderr, .. } => assert_eq!(stderr.as_deref(), Some("\u{FFFD}")),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn test_run_and_capture_all_display_shows_stderr() {
    let err = "sh -c 'echo out; echo boom >&2; exit 1'"
        .run_and_capture_all()
        .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("failed with"));
    assert!(msg.ends_with(": boom"));

    // Note: The command itself appears in the message, so only check what follows the status.
    let detail = msg.split("failed with").nth(1).unwrap();
    assert!(!detail.contains("out"));
}

#[test]
fn test_run_and_capture_all_display_omits_stdout_when_stderr_empty() {
    let err = "sh -c 'echo secret; exit 1'"
        .run_and_capture_all()
        .unwrap_err();
    let msg = err.to_string();

    // Note: The command itself appears in the message, so only check what follows the status.
    let detail = msg.split("failed with").nth(1).unwrap();
    assert!(!detail.contains("secret"));
    assert!(detail.trim().ends_with("exit status: 1"));
}

#[test]
fn test_run_and_capture_all_rejects_invalid_utf8_on_stdout() {
    assert!(matches!(
        ["sh", "-c", "printf '\\377'"].run_and_capture_all(),
        Err(Error::InvalidUtf8 { .. })
    ));
}

#[test]
fn test_run_and_capture_all_replaces_invalid_utf8_on_stderr() {
    let out = ["sh", "-c", "echo ok; printf 'a\\377b' >&2"]
        .run_and_capture_all()
        .unwrap();
    assert_eq!(out.stdout, "ok");
    assert_eq!(out.stderr, "a\u{FFFD}b");
}

#[test]
fn test_run_and_capture_all_empty_command() {
    assert!(matches!("".run_and_capture_all(), Err(Error::EmptyCommand)));
}

#[test]
fn test_run_and_capture_all_parse_error() {
    assert!(matches!(
        "echo 'unterminated".run_and_capture_all(),
        Err(Error::Parse { .. })
    ));
}

#[test]
fn test_run_and_capture_all_spawn_error() {
    assert!(matches!(
        "easy_cmd_no_such_program_xyz".run_and_capture_all(),
        Err(Error::Spawn { .. })
    ));
}

#[test]
fn test_run_and_capture_all_command_in_dir_uses_directory() {
    let dir = env::temp_dir().canonicalize().unwrap();
    let out = run_and_capture_all_command_in_dir("pwd", &dir).unwrap();
    assert_eq!(Path::new(&out.stdout).canonicalize().unwrap(), dir);
    assert_eq!(out.stderr, "");
}

#[test]
fn test_run_and_capture_all_command_in_dir_failed_carries_streams() {
    let dir = env::temp_dir();
    let err = run_and_capture_all_command_in_dir("sh -c 'echo out; echo err >&2; exit 2'", &dir)
        .unwrap_err();
    match err {
        Error::Failed {
            status,
            stdout,
            stderr,
            ..
        } => {
            assert_eq!(status.code(), Some(2));
            assert_eq!(stdout.as_deref(), Some("out"));
            assert_eq!(stderr.as_deref(), Some("err"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn test_run_and_capture_all_command_in_dir_missing_directory() {
    assert!(matches!(
        run_and_capture_all_command_in_dir("true", "/easy_cmd/no/such/dir"),
        Err(Error::Spawn { .. })
    ));
}

#[test]
fn test_run_and_capture_all_keeps_custom_stdin() {
    let expected = fs::read_to_string(MANIFEST).unwrap();
    let out = CatManifest.run_and_capture_all().unwrap();
    assert_eq!(out.stdout, expected.trim_end());
}

#[test]
fn test_run_and_capture_all_overrides_custom_output_streams() {
    /// Command that discards its own output streams.
    struct Discard;

    impl AsCommand for Discard {
        fn as_command(&self) -> Result<Command, Error> {
            let mut command = "sh -c 'echo out; echo err >&2'".as_command()?;
            command.stdout(Stdio::null()).stderr(Stdio::null());
            Ok(command)
        }
    }

    let out = Discard.run_and_capture_all().unwrap();
    assert_eq!(out.stdout, "out");
    assert_eq!(out.stderr, "err");
}
