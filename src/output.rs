/// Captured output of a finished command.
///
/// Both streams have trailing newlines removed. All trailing `\n` and `\r` characters are
/// stripped, including any `\r` that is not part of a newline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// The captured `stdout`.
    pub stdout: String,
    /// The captured `stderr`.
    pub stderr: String,
}
