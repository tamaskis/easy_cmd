use easy_cmd::{AsCommand, Error};
use std::env;
use std::process::{Command, Stdio};

#[test]
fn test_run_missing_program() {
    assert!(matches!(
        "definitely-not-a-program-xyz".run(),
        Err(Error::Spawn { .. })
    ));
}

#[test]
fn test_run_nonzero_exit() {
    match "sh -c 'exit 3'".run() {
        Err(Error::Failed { status, .. }) => assert_eq!(status.code(), Some(3)),
        other => panic!("unexpected: {other:?}"),
    }
}

#[test]
fn test_run_command_in_dir_success() {
    let dir = env::temp_dir().canonicalize().unwrap();
    easy_cmd::run_command_in_dir("true", &dir).unwrap();
}

#[test]
fn test_run_drains_piped_output() {
    /// Command that pipes its output streams and writes more to each than a pipe can hold.
    struct Piped;

    impl AsCommand for Piped {
        fn as_command(&self) -> Result<Command, Error> {
            let script = "head -c 1000000 /dev/zero; head -c 1000000 /dev/zero >&2";
            let mut command = ["sh", "-c", script].as_command()?;
            command.stdout(Stdio::piped()).stderr(Stdio::piped());
            Ok(command)
        }
    }

    // Note: This hangs if the pipes are not read.
    Piped.run().unwrap();
}
