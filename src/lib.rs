//! [![github]](https://github.com/tamaskis/easy_cmd)&ensp;[![crates-io]](https://crates.io/crates/easy-cmd)&ensp;[![docs-rs]](https://docs.rs/easy-cmd)
//!
//! [github]: https://img.shields.io/badge/github-8da0cb?style=for-the-badge&labelColor=555555&logo=github
//! [crates-io]: https://img.shields.io/badge/crates.io-fc8d62?style=for-the-badge&labelColor=555555&logo=rust
//! [docs-rs]: https://img.shields.io/badge/docs.rs-66c2a5?style=for-the-badge&labelColor=555555&logo=docs.rs
//!
//! Simple interfaces for running CLI commands from Rust.
//!
//! ```no_run
//! use easy_cmd::AsCommand;
//!
//! "git status".run()?;
//! let branch = "git branch --show-current".run_and_capture()?;
//! ["git", "commit", "-m", "message"].run()?;
//! # Ok::<(), easy_cmd::Error>(())
//! ```
//!
//! Strings are split with shell-style quoting. Use an array for dynamic arguments, since
//! `format!("rm {path}")` splits paths that contain spaces.
//!
//! Note that a backslash is an escape character in strings, so a Windows path such as
//! `C:\tools\a.exe` is mangled. Use an array, or forward slashes, for such paths.
//!
//! Likewise, an unquoted `#` at the start of a word begins a comment, so the rest of that line is
//! silently dropped: `"echo a #b c"` runs `echo a`. Quote it (`'#b'`), or use an array.
//!
//! # Security
//!
//! Commands run directly, not through a shell, so metacharacters like `;`, `|`, and `$()` have no
//! special meaning. The one exception is batch files on Windows, described below. Keep these in
//! mind:
//!
//! * **Batch files on Windows run through `cmd.exe`.** The standard library escapes the arguments of
//!   `.bat` and `.cmd` programs, or returns an error if it cannot do so safely. The script can still
//!   expand its arguments in unsafe ways, so avoid passing it untrusted input. See
//!   [the `std::process` documentation](std::process#batch-file-special-handling).
//! * **Don't interpolate untrusted input into command strings.** It is split into arguments, so an
//!   attacker can add their own, such as extra flags. A `#` can also remove the arguments that follow
//!   it. Use an array, and put `--` before untrusted values where the program supports it.
//! * **Don't let untrusted input choose the program.** Whatever is named gets run, and bare names
//!   are looked up on `PATH`.
//! * **Errors contain the full command line.** Don't pass secrets as arguments if errors may be
//!   logged or shown.
//! * **The `Debug` output of errors can contain captured output.** [`Display`](std::fmt::Display)
//!   omits captured `stdout`, but `Debug` includes it. `unwrap`, `expect`, and returning an error
//!   from `main` all print `Debug`. If the output may be sensitive, handle the error or print it
//!   with `Display`, which still includes captured `stderr`.
//! * **Output is buffered in memory, and there is no timeout.** A misbehaving child can use
//!   unbounded memory or run forever.
//! * **The child inherits the parent's environment and `stdin`.** The one exception is
//!   `run_and_capture_all`, which closes `stdin`.

// Linter setup.
#![warn(missing_docs, clippy::all, clippy::pedantic, clippy::cargo)]
#![deny(rustdoc::broken_intra_doc_links)]

// Module declarations.
mod error;
mod functions;
mod output;
mod traits;

// Re-exports.
pub use crate::error::Error;
pub use crate::functions::{
    run_and_capture_all_command, run_and_capture_all_command_in_dir, run_and_capture_command,
    run_and_capture_command_in_dir, run_command, run_command_in_dir,
};
pub use crate::output::Output;
pub use crate::traits::AsCommand;
