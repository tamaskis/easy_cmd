# Changelog

## 0.2.0

1. Added `AsCommand::run` and `AsCommand::run_and_capture`.
1. Added `run_and_capture_command` and `run_and_capture_command_in_dir`.
1. Added `run_command_in_dir`. `run_command` no longer takes a directory argument.
1. Added `run_and_capture_all_command`, `run_and_capture_all_command_in_dir`, and `AsCommand::run_and_capture_all`. They capture both `stdout` and `stderr` and return them in the new `easy_cmd::Output` struct. Unlike the other functions, they close `stdin` instead of inheriting it, and they print nothing while the command runs.
1. The `run_and_capture_all*` functions decode `stderr` lossily and return `Error::InvalidUtf8` only for invalid `stdout`. `Error::Failed` is displayed with `stderr` only, never `stdout`.
1. `run_and_capture_command` and `run_and_capture_command_in_dir` inherit `stdin` and `stderr`, and capture only `stdout`. The captured `stdout` is not included in the error when the command fails.
1. A `stdin` set by a custom `AsCommand` implementation is kept by every function. A custom `stderr` is kept by every function that does not capture `stderr`.
1. `AsCommand::run`, `run_command`, and `run_command_in_dir` read and discard `stdout` and `stderr` if a custom `AsCommand` implementation pipes them, so the command cannot hang on a full pipe.
1. Added `easy_cmd::Error`, which implements `std::error::Error`. Functions no longer return `String` errors.
1. Failures after the program has started are returned as `Error::Wait`, separate from `Error::Spawn`.
1. `AsCommand::as_command` now returns a `Result`. Unmatched quotes and empty commands no longer panic.
1. `AsCommand` is now implemented for slices, arrays, and vectors of any `AsRef<str>` type, not only `&str` and `String`.
1. Removed the `run_command!` and `run_command_in_dir!` macros. Use `run_command`, `run_command_in_dir`, or `AsCommand::run` instead.
1. Updated `shell-words` dependency from `1.1.0` to `1.1.1`.

## 0.1.1

1. Fixed documentation.

## 0.1.0

1. Initial release.