use easy_cmd::{AsCommand, Error, run_and_capture_command, run_and_capture_command_in_dir};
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
fn test_run_and_capture_strips_trailing_newlines_only() {
    assert_eq!(
        run_and_capture_command("printf 'a \\n b\\n\\n'").unwrap(),
        "a \n b"
    );
}

#[test]
fn test_run_and_capture_rejects_invalid_utf8() {
    assert!(matches!(
        run_and_capture_command(&["printf", "\\377"]),
        Err(Error::InvalidUtf8 { .. })
    ));
}

#[test]
fn test_run_and_capture_command_in_dir_uses_directory() {
    let dir = env::temp_dir().canonicalize().unwrap();
    let out = run_and_capture_command_in_dir("pwd", &dir).unwrap();
    assert_eq!(Path::new(&out).canonicalize().unwrap(), dir);
}

#[test]
fn test_run_and_capture_keeps_custom_stdin() {
    let expected = fs::read_to_string(MANIFEST).unwrap();
    assert_eq!(CatManifest.run_and_capture().unwrap(), expected.trim_end());
}

#[test]
fn test_run_and_capture_overrides_custom_stdout() {
    /// Command that discards its own `stdout`.
    struct Discard;

    impl AsCommand for Discard {
        fn as_command(&self) -> Result<Command, Error> {
            let mut command = "echo out".as_command()?;
            command.stdout(Stdio::null());
            Ok(command)
        }
    }

    assert_eq!(Discard.run_and_capture().unwrap(), "out");
}
