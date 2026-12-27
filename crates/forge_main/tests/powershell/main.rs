//! Tests of the PowerShell plugin in a real PowerShell.
//!
//! `WISSETTY_TEST_PWSH` names the program. Without it, the tests use the `pwsh`
//! of the system, and do nothing when there is none.

mod commands;
mod plugin;
mod terminal;
