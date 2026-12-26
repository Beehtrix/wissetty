//! Runs the Bash plugin in a pseudo-terminal, with a stand-in for the binary
//! that records how the plugin calls it.
//!
//! `WISSETTY_TEST_BASH` names the Bash binary, by default `bash` from `PATH`.
//! `WISSETTY_TEST_BASH_VERSION` makes the tests fail when that binary has
//! another version. `WISSETTY_TEST_BLESH` names a `ble.sh` file. Without it the
//! tests with ble.sh have nothing to check.
#![cfg(unix)]

mod blesh;
mod commands;
mod plugin;
mod terminal;
