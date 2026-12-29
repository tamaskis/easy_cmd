use crate::error::Error;
use crate::functions::{capture_all_prepared, capture_prepared, run_prepared};
use crate::output::Output;
use std::process::Command;

/// Trait to convert various types into a [`Command`] and to run them.
pub trait AsCommand {
    /// Converts the implementing type into a [`Command`].
    ///
    /// # Returns
    ///
    /// A [`Command`] object, or an [`Error`] if the command is empty or cannot be parsed.
    ///
    /// # Errors
    ///
    /// If the command is empty or cannot be parsed.
    ///
    /// # Note
    ///
    /// Custom implementations can set `stdin`, `stdout`, and `stderr` on the returned [`Command`].
    /// These settings replace the defaults described on the other methods, except that a captured
    /// stream is always captured.
    ///
    /// Avoid setting `stdout` or `stderr` to [`Stdio::piped`](std::process::Stdio::piped).
    /// [`run`](AsCommand::run) discards piped output, and
    /// [`run_and_capture`](AsCommand::run_and_capture) discards a piped `stderr`.
    ///
    /// # Example
    ///
    /// ```
    /// use easy_cmd::AsCommand;
    ///
    /// let from_str = "echo \"Hello, World!\"".as_command()?;
    /// let from_slice = ["echo", "Hello, World!"].as_command()?;
    /// assert_eq!(from_str.get_program(), from_slice.get_program());
    /// # Ok::<(), easy_cmd::Error>(())
    /// ```
    fn as_command(&self) -> Result<Command, Error>;

    /// Runs the command, inheriting stdio. A non-zero exit is an error.
    ///
    /// `stdin`, `stdout`, and `stderr` are all inherited, so nothing is captured. The returned
    /// [`Error::Failed`] therefore has `stdout: None` and `stderr: None`.
    ///
    /// # Errors
    ///
    /// If the command cannot be built, cannot be spawned, or exits with a non-zero status.
    ///
    /// # Example
    ///
    /// ```
    /// use easy_cmd::AsCommand;
    ///
    /// "git status".run()?;
    /// # Ok::<(), easy_cmd::Error>(())
    /// ```
    fn run(&self) -> Result<(), Error> {
        run_prepared(self.as_command()?)
    }

    /// Runs the command and returns `stdout` without trailing newlines.
    ///
    /// `stdin` and `stderr` are inherited, so prompts and error messages reach the terminal as the
    /// command runs. Because `stderr` is not captured, the returned [`Error::Failed`] has
    /// `stderr: None`. Use [`run_and_capture_all`](AsCommand::run_and_capture_all) to capture it.
    ///
    /// All trailing `\n` and `\r` characters are stripped, including any `\r` that is not part of a
    /// newline.
    ///
    /// # Errors
    ///
    /// If the command cannot be built, cannot be spawned, or exits with a non-zero status.
    ///
    /// # Example
    ///
    /// ```
    /// use easy_cmd::AsCommand;
    ///
    /// assert_eq!("echo hi".run_and_capture()?, "hi");
    /// # Ok::<(), easy_cmd::Error>(())
    /// ```
    fn run_and_capture(&self) -> Result<String, Error> {
        capture_prepared(self.as_command()?)
    }

    /// Runs the command and returns its `stdout` and `stderr`, each without trailing newlines.
    ///
    /// Unlike [`run`](AsCommand::run) and [`run_and_capture`](AsCommand::run_and_capture), `stdin`
    /// is closed instead of inherited, so a command that reads `stdin` sees end-of-file. Nothing is
    /// printed while the command runs. Output is returned only after the command exits, which
    /// makes this suitable for running commands in parallel.
    ///
    /// All trailing `\n` and `\r` characters are stripped, including any `\r` that is not part of a
    /// newline.
    ///
    /// # Errors
    ///
    /// If the command cannot be built, cannot be spawned, exits with a non-zero status, or writes
    /// invalid UTF-8 to `stdout`. Invalid UTF-8 in `stderr` is replaced with `U+FFFD`.
    ///
    /// # Example
    ///
    /// ```
    /// use easy_cmd::AsCommand;
    ///
    /// let out = "echo hi".run_and_capture_all()?;
    /// assert_eq!(out.stdout, "hi");
    /// assert_eq!(out.stderr, "");
    /// # Ok::<(), easy_cmd::Error>(())
    /// ```
    fn run_and_capture_all(&self) -> Result<Output, Error> {
        capture_all_prepared(self.as_command()?)
    }
}

impl<S> AsCommand for [S]
where
    S: AsRef<str>,
{
    fn as_command(&self) -> Result<Command, Error> {
        // Split the program from its arguments.
        let (program, args) = self.split_first().ok_or(Error::EmptyCommand)?;

        // Build the command.
        let mut command = Command::new(program.as_ref());
        command.args(args.iter().map(AsRef::as_ref));

        Ok(command)
    }
}

impl<S> AsCommand for &[S]
where
    S: AsRef<str>,
{
    fn as_command(&self) -> Result<Command, Error> {
        self[..].as_command()
    }
}

impl<S, const N: usize> AsCommand for [S; N]
where
    S: AsRef<str>,
{
    fn as_command(&self) -> Result<Command, Error> {
        self.as_slice().as_command()
    }
}

impl<S> AsCommand for Vec<S>
where
    S: AsRef<str>,
{
    fn as_command(&self) -> Result<Command, Error> {
        self.as_slice().as_command()
    }
}

impl AsCommand for str {
    fn as_command(&self) -> Result<Command, Error> {
        let parts = shell_words::split(self).map_err(|source| Error::Parse {
            input: self.to_string(),
            source,
        })?;
        parts.as_command()
    }
}

impl AsCommand for &str {
    fn as_command(&self) -> Result<Command, Error> {
        (**self).as_command()
    }
}

impl AsCommand for String {
    fn as_command(&self) -> Result<Command, Error> {
        self.as_str().as_command()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper function to check if the command matches the expected program and arguments.
    ///
    /// # Arguments
    ///
    /// * `cmd` - The command to check.
    /// * `expected_program` - The expected program name.
    /// * `expected_args` - The expected arguments for the command.
    fn check_command(cmd: &Command, expected_program: &str, expected_args: &[&str]) {
        assert_eq!(cmd.get_program().to_str().unwrap(), expected_program);
        let args: Vec<&str> = cmd.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args, expected_args);
    }

    #[test]
    fn test_as_command_from_str_slice_reference() {
        let cmd: &[&str] = &["echo", "Hello, world!"];
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_string_slice_reference() {
        let cmd: &[String] = &[String::from("echo"), String::from("Hello, world!")];
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_str_array() {
        let cmd: [&str; 2] = ["echo", "Hello, world!"];
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_string_array() {
        let cmd: [String; 2] = [String::from("echo"), String::from("Hello, world!")];
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_str_vector() {
        let cmd: Vec<&str> = vec!["echo", "Hello, world!"];
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_string_vector() {
        let cmd: Vec<String> = vec![String::from("echo"), String::from("Hello, world!")];
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_string_reference_array() {
        let (program, arg) = (String::from("echo"), String::from("Hello, world!"));
        let cmd = [&program, &arg].as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_str() {
        let cmd: &str = "echo \"Hello, world!\"";
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_as_command_from_string() {
        let cmd: String = "echo \"Hello, world!\"".into();
        let cmd = cmd.as_command().unwrap();
        check_command(&cmd, "echo", &["Hello, world!"]);
    }

    #[test]
    fn test_unmatched_quote_is_parse_error() {
        assert!(matches!("echo \"hi".as_command(), Err(Error::Parse { .. })));
    }

    #[test]
    fn test_empty_is_error() {
        assert!(matches!("".as_command(), Err(Error::EmptyCommand)));
        let empty: &[&str] = &[];
        assert!(matches!(empty.as_command(), Err(Error::EmptyCommand)));
    }

    #[test]
    fn test_array_argument_with_quotes_is_one_arg() {
        let cmd = ["echo", "a \"b\" c"].as_command().unwrap();
        check_command(&cmd, "echo", &["a \"b\" c"]);
    }
}
