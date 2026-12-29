use crate::error::Error;
use crate::output::Output;
use crate::traits::AsCommand;
use std::io;
use std::path::Path;
use std::process::{self, Command, ExitStatus, Stdio};

/// Checks the exit status of a finished command.
///
/// # Arguments
///
/// * `command` - The command that finished.
/// * `status` - The exit status of the command.
/// * `stdout` - The captured `stdout`, or `None` if it was not captured.
/// * `stderr` - The captured `stderr`, or `None` if it was not captured.
///
/// # Returns
///
/// `Ok(())` if the status indicates success, otherwise an [`Error::Failed`] that carries the
/// captured streams.
fn check_status(
    command: &Command,
    status: ExitStatus,
    stdout: Option<&[u8]>,
    stderr: Option<&[u8]>,
) -> Result<(), Error> {
    // A zero exit status is a success.
    if status.success() {
        return Ok(());
    }

    // Anything else is a failure.
    Err(Error::Failed {
        command: format!("{command:?}"),
        status,
        stdout: stdout.map(decode_lossy),
        stderr: stderr.map(decode_lossy),
    })
}

/// Decodes captured bytes lossily and strips trailing newlines.
///
/// # Arguments
///
/// * `bytes` - The captured bytes.
///
/// # Returns
///
/// The decoded text without trailing newlines. Invalid UTF-8 is replaced with `U+FFFD`.
fn decode_lossy(bytes: &[u8]) -> String {
    // Decode the bytes and strip all trailing `\n` and `\r` characters.
    String::from_utf8_lossy(bytes)
        .trim_end_matches(['\n', '\r'])
        .to_string()
}

/// `errno` value of `ECHILD` ("no child processes"). It is the same on all major Unix platforms.
const ECHILD: i32 = 10;

/// Builds an [`Error::Spawn`].
///
/// # Arguments
///
/// * `command` - The command that could not be started.
/// * `source` - The underlying I/O error.
///
/// # Returns
///
/// The [`Error::Spawn`].
fn spawn_error(command: &Command, source: io::Error) -> Error {
    Error::Spawn {
        command: format!("{command:?}"),
        source,
    }
}

/// Builds an [`Error::Wait`].
///
/// # Arguments
///
/// * `command` - The command that was started but could not be waited on.
/// * `source` - The underlying I/O error.
///
/// # Returns
///
/// The [`Error::Wait`].
fn wait_error(command: &Command, source: io::Error) -> Error {
    Error::Wait {
        command: format!("{command:?}"),
        source,
    }
}

/// Checks whether an error from [`Command::output`] happened after the program started.
///
/// # Arguments
///
/// * `source` - The error returned by [`Command::output`].
///
/// # Returns
///
/// `true` if the error came from waiting on the child, `false` if it came from starting it.
///
/// # Note
///
/// On Unix, waiting on a child fails with `ECHILD`, which starting a program never returns. On
/// other platforms the two cases cannot be told apart, so this returns `false`.
fn is_wait_failure(source: &io::Error) -> bool {
    cfg!(unix) && source.raw_os_error() == Some(ECHILD)
}

/// Runs a prepared command to completion and collects its output.
///
/// # Arguments
///
/// * `command` - The command to run.
///
/// # Returns
///
/// The raw process output, or an [`Error`].
///
/// # Errors
///
/// If the command cannot be spawned or waited on.
fn output_of(command: &mut Command) -> Result<process::Output, Error> {
    // Run the command, collecting whatever streams are piped.
    //
    // Note: `spawn` followed by `wait_with_output` would separate the two kinds of failure, but
    // `spawn` inherits an unset `stdin`. Only `output` closes it while keeping a `stdin` set by
    // `as_command`.
    command.output().map_err(|source| {
        if is_wait_failure(&source) {
            wait_error(command, source)
        } else {
            spawn_error(command, source)
        }
    })
}

/// Builds a command from `cmd` and sets its working directory.
///
/// # Arguments
///
/// * `cmd` - The command to build.
/// * `dir` - The directory to run the command in.
///
/// # Returns
///
/// The [`Command`], or an [`Error`] if `cmd` is empty or cannot be parsed.
///
/// # Errors
///
/// If the command is empty or cannot be parsed.
fn command_in_dir<C, P>(cmd: &C, dir: P) -> Result<Command, Error>
where
    C: AsCommand + ?Sized,
    P: AsRef<Path>,
{
    // Build the command and set its working directory.
    let mut command = cmd.as_command()?;
    command.current_dir(dir);

    Ok(command)
}

/// Spawns a command, waits for it to finish, and checks its exit status.
///
/// # Arguments
///
/// * `command` - The command to run.
///
/// # Returns
///
/// The raw `stdout`, which is empty unless it is piped, or an [`Error`].
///
/// # Errors
///
/// If the command cannot be spawned, cannot be waited on, or exits with a non-zero status.
///
/// # Note
///
/// Any stream that is not already set is inherited from the parent process. This comes for free
/// from [`Command::spawn`]. A piped `stderr` is read and discarded.
fn spawn_and_wait(command: &mut Command) -> Result<Vec<u8>, Error> {
    // Run the command.
    //
    // Note: Spawning and waiting are separate steps (instead of `status`) so that a failure after
    // the program started is not reported as a failure to start it. `wait_with_output` also drains
    // piped streams, so the command cannot hang on a full pipe.
    let child = command
        .spawn()
        .map_err(|source| spawn_error(command, source))?;
    let output = child
        .wait_with_output()
        .map_err(|source| wait_error(command, source))?;

    // Convert a non-zero exit status into an error.
    //
    // Note: The captured `stdout` is deliberately left out of the error. It is data, not a
    // diagnostic, and it can be arbitrarily large or sensitive.
    check_status(command, output.status, None, None)?;

    Ok(output.stdout)
}

/// Runs a prepared command. A non-zero exit is an error.
///
/// # Arguments
///
/// * `command` - The command to run.
///
/// # Returns
///
/// `Ok(())` if the command exits with status zero, otherwise an [`Error`].
///
/// # Errors
///
/// If the command cannot be spawned, cannot be waited on, or exits with a non-zero status.
///
/// # Note
///
/// `stdin`, `stdout`, and `stderr` are inherited from the parent process unless they are already
/// set. Piped output is discarded.
pub(crate) fn run_prepared(mut command: Command) -> Result<(), Error> {
    // Run the command, discarding any piped output.
    spawn_and_wait(&mut command).map(drop)
}

/// Runs a prepared command and returns its `stdout` without trailing newlines.
///
/// # Arguments
///
/// * `command` - The command to run.
///
/// # Returns
///
/// The captured `stdout`, or an [`Error`].
///
/// # Errors
///
/// If the command cannot be spawned, cannot be waited on, exits with a non-zero status, or writes
/// invalid UTF-8 to `stdout`.
///
/// # Note
///
/// `stdin` and `stderr` are inherited from the parent process, so prompts and error messages
/// behave as they do for [`run_prepared`]. Only `stdout` is captured, and it is not included in the
/// returned [`Error::Failed`].
pub(crate) fn capture_prepared(mut command: Command) -> Result<String, Error> {
    // Capture `stdout` only.
    //
    // Note: `spawn` inherits any stream that is not already set, so a `stdin` or `stderr` set by
    // `as_command` is kept.
    command.stdout(Stdio::piped());
    let stdout = spawn_and_wait(&mut command)?;

    // Decode `stdout`.
    decode(&command, stdout)
}

/// Runs a prepared command with both output streams captured.
///
/// # Arguments
///
/// * `command` - The command to run.
///
/// # Returns
///
/// The captured `stdout` and `stderr`, or an [`Error`].
///
/// # Errors
///
/// If the command cannot be spawned, cannot be waited on, exits with a non-zero status, or writes
/// invalid UTF-8 to `stdout`.
///
/// # Note
///
/// Invalid UTF-8 in `stderr` is replaced with `U+FFFD` instead of causing an error. `stdin` is
/// closed, and nothing is printed while the command runs. Output is returned only after
/// the command exits.
pub(crate) fn capture_all_prepared(mut command: Command) -> Result<Output, Error> {
    // Capture both output streams.
    //
    // Note: `output` closes `stdin` unless it was already set by `as_command`.
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let output = output_of(&mut command)?;

    // Convert a non-zero exit status into an error.
    check_status(
        &command,
        output.status,
        Some(&output.stdout),
        Some(&output.stderr),
    )?;

    // Decode `stdout` strictly, since it is data, and `stderr` lossily, since it is a diagnostic.
    Ok(Output {
        stdout: decode(&command, output.stdout)?,
        stderr: decode_lossy(&output.stderr),
    })
}

/// Decodes captured bytes as UTF-8 and strips trailing newlines.
///
/// # Arguments
///
/// * `command` - The command that produced the bytes.
/// * `bytes` - The captured bytes.
///
/// # Returns
///
/// The decoded text without trailing newlines, or [`Error::InvalidUtf8`].
///
/// # Errors
///
/// If `bytes` is not valid UTF-8.
fn decode(command: &Command, bytes: Vec<u8>) -> Result<String, Error> {
    // Decode the bytes.
    let mut text = String::from_utf8(bytes).map_err(|source| Error::InvalidUtf8 {
        command: format!("{command:?}"),
        source,
    })?;

    // Strip all trailing `\n` and `\r` characters.
    let trimmed = text.trim_end_matches(['\n', '\r']).len();
    text.truncate(trimmed);

    Ok(text)
}

/// Runs a system command in the current working directory.
///
/// # Arguments
///
/// * `cmd` - The command to run: a string, a collection of strings, or any other type that
///   implements [`AsCommand`].
///
/// # Returns
///
/// `Ok(())` if the command exits with status zero, otherwise an [`Error`].
///
/// # Errors
///
/// If the command is empty, cannot be parsed, cannot be spawned, or exits with a non-zero
/// status.
///
/// # Note
///
/// `stdin`, `stdout`, and `stderr` are inherited from the parent process. Nothing is captured, so
/// the returned [`Error::Failed`] has `stdout: None` and `stderr: None`.
///
/// # Example
///
/// ```
/// use easy_cmd::run_command;
///
/// run_command("git status")?;
/// run_command(&["git", "status"])?;
/// # Ok::<(), easy_cmd::Error>(())
/// ```
pub fn run_command<C>(cmd: &C) -> Result<(), Error>
where
    C: AsCommand + ?Sized,
{
    // Build and run the command.
    run_prepared(cmd.as_command()?)
}

/// Runs a system command in a specific directory.
///
/// # Arguments
///
/// * `cmd` - The command to run: a string, a collection of strings, or any other type that
///   implements [`AsCommand`].
/// * `dir` - The directory to run the command in.
///
/// # Returns
///
/// `Ok(())` if the command exits with status zero, otherwise an [`Error`].
///
/// # Errors
///
/// If the command is empty, cannot be parsed, cannot be spawned, or exits with a non-zero
/// status.
///
/// # Note
///
/// `stdin`, `stdout`, and `stderr` are inherited from the parent process. Nothing is captured, so
/// the returned [`Error::Failed`] has `stdout: None` and `stderr: None`.
///
/// # Example
///
/// ```
/// use easy_cmd::run_command_in_dir;
///
/// run_command_in_dir("ls -la", "src")?;
/// # Ok::<(), easy_cmd::Error>(())
/// ```
pub fn run_command_in_dir<C, P>(cmd: &C, dir: P) -> Result<(), Error>
where
    C: AsCommand + ?Sized,
    P: AsRef<Path>,
{
    // Build and run the command in the directory.
    run_prepared(command_in_dir(cmd, dir)?)
}

/// Runs a system command in the current working directory and returns its `stdout` without trailing
/// newlines.
///
/// # Arguments
///
/// * `cmd` - The command to run: a string, a collection of strings, or any other type that
///   implements [`AsCommand`].
///
/// # Returns
///
/// The captured `stdout`, or an [`Error`].
///
/// # Errors
///
/// If the command is empty, cannot be parsed, cannot be spawned, or exits with a non-zero
/// status.
///
/// # Note
///
/// `stdin` and `stderr` are inherited from the parent process. Only `stdout` is captured, and the
/// returned [`Error::Failed`] has `stdout: None` and `stderr: None`.
///
/// All trailing `\n` and `\r` characters are stripped, including any `\r` that is not part of a
/// newline.
///
/// # Example
///
/// ```
/// use easy_cmd::run_and_capture_command;
///
/// let out = run_and_capture_command("echo hello")?;
/// assert_eq!(out, "hello");
/// # Ok::<(), easy_cmd::Error>(())
/// ```
pub fn run_and_capture_command<C>(cmd: &C) -> Result<String, Error>
where
    C: AsCommand + ?Sized,
{
    // Build, run, and capture the command.
    capture_prepared(cmd.as_command()?)
}

/// Runs a system command in a specific directory and returns its `stdout` without trailing
/// newlines.
///
/// # Arguments
///
/// * `cmd` - The command to run: a string, a collection of strings, or any other type that
///   implements [`AsCommand`].
/// * `dir` - The directory to run the command in.
///
/// # Returns
///
/// The captured `stdout`, or an [`Error`].
///
/// # Errors
///
/// If the command is empty, cannot be parsed, cannot be spawned, or exits with a non-zero
/// status.
///
/// # Note
///
/// `stdin` and `stderr` are inherited from the parent process. Only `stdout` is captured, and the
/// returned [`Error::Failed`] has `stdout: None` and `stderr: None`.
///
/// All trailing `\n` and `\r` characters are stripped, including any `\r` that is not part of a
/// newline.
///
/// # Example
///
/// ```
/// use easy_cmd::run_and_capture_command_in_dir;
///
/// let out = run_and_capture_command_in_dir("ls", "src")?;
/// assert!(out.contains("lib.rs"));
/// # Ok::<(), easy_cmd::Error>(())
/// ```
pub fn run_and_capture_command_in_dir<C, P>(cmd: &C, dir: P) -> Result<String, Error>
where
    C: AsCommand + ?Sized,
    P: AsRef<Path>,
{
    // Build and run the command in the directory.
    capture_prepared(command_in_dir(cmd, dir)?)
}

/// Runs a system command in the current working directory and returns its `stdout` and `stderr`,
/// each without trailing newlines.
///
/// # Arguments
///
/// * `cmd` - The command to run: a string, a collection of strings, or any other type that
///   implements [`AsCommand`].
///
/// # Returns
///
/// The captured `stdout` and `stderr`, or an [`Error`].
///
/// # Errors
///
/// If the command is empty, cannot be parsed, cannot be spawned, exits with a non-zero status, or
/// writes invalid UTF-8 to `stdout`. Invalid UTF-8 in `stderr` is replaced with `U+FFFD`.
///
/// # Note
///
/// Unlike [`run_command`] and [`run_and_capture_command`], `stdin` is closed instead of inherited,
/// so a command that reads `stdin` sees end-of-file. Nothing is printed while the command runs.
/// Output is returned only after the command exits.
///
/// All trailing `\n` and `\r` characters are stripped, including any `\r` that is not part of a
/// newline.
///
/// # Example
///
/// ```
/// use easy_cmd::run_and_capture_all_command;
///
/// let out = run_and_capture_all_command("echo hello")?;
/// assert_eq!(out.stdout, "hello");
/// assert_eq!(out.stderr, "");
/// # Ok::<(), easy_cmd::Error>(())
/// ```
pub fn run_and_capture_all_command<C>(cmd: &C) -> Result<Output, Error>
where
    C: AsCommand + ?Sized,
{
    // Build, run, and capture the command.
    capture_all_prepared(cmd.as_command()?)
}

/// Runs a system command in a specific directory and returns its `stdout` and `stderr`, each
/// without trailing newlines.
///
/// # Arguments
///
/// * `cmd` - The command to run: a string, a collection of strings, or any other type that
///   implements [`AsCommand`].
/// * `dir` - The directory to run the command in.
///
/// # Returns
///
/// The captured `stdout` and `stderr`, or an [`Error`].
///
/// # Errors
///
/// If the command is empty, cannot be parsed, cannot be spawned, exits with a non-zero status, or
/// writes invalid UTF-8 to `stdout`. Invalid UTF-8 in `stderr` is replaced with `U+FFFD`.
///
/// # Note
///
/// Unlike [`run_command_in_dir`] and [`run_and_capture_command_in_dir`], `stdin` is closed instead
/// of inherited, so a command that reads `stdin` sees end-of-file. Nothing is printed while the
/// command runs. Output is returned only after the command exits.
///
/// All trailing `\n` and `\r` characters are stripped, including any `\r` that is not part of a
/// newline.
///
/// # Example
///
/// ```
/// use easy_cmd::run_and_capture_all_command_in_dir;
///
/// let out = run_and_capture_all_command_in_dir("ls", "src")?;
/// assert!(out.stdout.contains("lib.rs"));
/// # Ok::<(), easy_cmd::Error>(())
/// ```
pub fn run_and_capture_all_command_in_dir<C, P>(cmd: &C, dir: P) -> Result<Output, Error>
where
    C: AsCommand + ?Sized,
    P: AsRef<Path>,
{
    // Build and run the command in the directory.
    capture_all_prepared(command_in_dir(cmd, dir)?)
}
