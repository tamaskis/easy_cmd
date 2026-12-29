use shell_words::ParseError;
use std::error;
use std::fmt;
use std::io;
use std::process::ExitStatus;
use std::string::FromUtf8Error;

/// Error returned when a command cannot be built, run, or captured.
#[derive(Debug)]
pub enum Error {
    /// The command string could not be parsed (e.g., it has an unmatched quote).
    Parse {
        /// The string that failed to parse.
        input: String,

        /// The underlying parse error.
        source: ParseError,
    },
    /// The command has no program (e.g., `""` or an empty slice).
    EmptyCommand,
    /// The program could not be started.
    Spawn {
        /// The command that failed to start.
        command: String,
        /// The underlying I/O error.
        source: io::Error,
    },
    /// The program was started, but waiting for it to finish failed.
    ///
    /// The program may have run to completion, so retrying can repeat its side effects. On Unix,
    /// this happens when the parent process ignores `SIGCHLD`.
    ///
    /// On platforms other than Unix, `run_and_capture_all` reports this case as
    /// [`Error::Spawn`], since the standard library does not distinguish the two.
    Wait {
        /// The command that could not be waited on.
        command: String,
        /// The underlying I/O error.
        source: io::Error,
    },
    /// The command ran but exited with a non-zero status.
    Failed {
        /// The command that failed.
        command: String,
        /// The exit status of the command.
        status: ExitStatus,

        /// The captured `stdout`, decoded lossily, or `None` if it was not captured.
        ///
        /// This is never included in the [`Display`](fmt::Display) output, since it can be large
        /// or sensitive. It is included in the [`Debug`] output, which `unwrap` and `expect` print.
        stdout: Option<String>,

        /// The captured `stderr`, decoded lossily, or `None` if it was not captured.
        ///
        /// This is always `None` for `run` and `run_and_capture`, which let `stderr` through to
        /// the parent process instead of capturing it.
        stderr: Option<String>,
    },
    /// The command's standard output or standard error was not valid UTF-8.
    InvalidUtf8 {
        /// The command whose output was invalid.
        command: String,
        /// The underlying conversion error.
        ///
        /// This holds the raw output bytes, which are included in the [`Debug`] output.
        source: FromUtf8Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Parse { input, source } => {
                write!(f, "failed to parse command {input:?}: {source}")
            }
            Error::EmptyCommand => write!(f, "empty command"),
            Error::Spawn { command, source } => {
                write!(f, "failed to run command {command}: {source}")
            }
            Error::Wait { command, source } => {
                write!(f, "failed to wait for command {command}: {source}")
            }
            Error::Failed {
                command,
                status,
                stderr,
                ..
            } => {
                // Base message.
                write!(f, "command {command} failed with {status}")?;

                // Append the captured stderr, if it has text. Note: stdout is deliberately left
                // out, since it is data, not a diagnostic.
                match stderr.as_deref().map(str::trim) {
                    Some(text) if !text.is_empty() => write!(f, ": {text}"),
                    _ => Ok(()),
                }
            }
            Error::InvalidUtf8 { command, source } => {
                write!(f, "command {command} produced invalid UTF-8: {source}")
            }
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Error::Parse { source, .. } => Some(source),
            Error::Spawn { source, .. } | Error::Wait { source, .. } => Some(source),
            Error::InvalidUtf8 { source, .. } => Some(source),
            _ => None,
        }
    }
}
