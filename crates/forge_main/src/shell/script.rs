use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

use anyhow::{Context, Result};

use super::{Shell, ShellSpec, normalize_script};

impl Shell {
    /// Runs diagnostics on the shell environment with streaming output.
    ///
    /// # Errors
    ///
    /// Returns error if the script cannot be executed or reports a failure
    pub fn run_doctor(self) -> Result<()> {
        let spec = self.spec();
        run_script(spec, spec.doctor, "doctor")
    }

    /// Shows the keyboard shortcuts with streaming output.
    ///
    /// # Errors
    ///
    /// Returns error if the script cannot be executed or reports a failure
    pub fn run_keyboard(self) -> Result<()> {
        let spec = self.spec();
        run_script(spec, spec.keyboard, "keyboard")
    }
}

/// Executes an embedded script with streaming output and, on Unix, without
/// access to the terminal
///
/// # Arguments
///
/// * `spec` - The shell that runs the script
/// * `content` - The script content to execute
/// * `script_name` - Descriptive name for the script (used in error messages)
///
/// # Errors
///
/// Returns error if the script cannot be executed, if output streaming fails,
/// or if the script exits with a non-zero status code
fn run_script(spec: &ShellSpec, content: &str, script_name: &str) -> Result<()> {
    let content = normalize_script(content);
    let mut command = Command::new(spec.command);

    // Command::arg() forwards the script without shell interpretation, so
    // embedded quotes are safe
    command.args(spec.script_arguments).arg(&content);

    // The scripts start interactive shells. Those would take over the terminal
    // and could suspend the program that runs this one, so they get none.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;

        // SAFETY: setsid may be called between fork and exec
        unsafe {
            command.pre_exec(|| {
                nix::unistd::setsid()?;
                Ok(())
            });
        }
    }

    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context(format!(
            "Failed to execute {} {script_name} script{}",
            spec.command, spec.install_hint
        ))?;

    // Get stdout and stderr handles
    let stdout = child.stdout.take().context("Failed to capture stdout")?;
    let stderr = child.stderr.take().context("Failed to capture stderr")?;

    // Use scoped threads for safer streaming with automatic joining
    std::thread::scope(|s| {
        // Stream stdout line by line
        s.spawn(|| {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => println!("{line}"),
                    Err(e) => eprintln!("Error reading stdout: {e}"),
                }
            }
        });

        // Stream stderr line by line
        s.spawn(|| {
            for line in BufReader::new(stderr).lines() {
                match line {
                    Ok(line) => eprintln!("{line}"),
                    Err(e) => eprintln!("Error reading stderr: {e}"),
                }
            }
        });
    });

    // Wait for the child process to complete
    let status = child.wait().context(format!(
        "Failed to wait for {} {script_name} script",
        spec.command
    ))?;

    if !status.success() {
        let exit_code = status
            .code()
            .map_or_else(|| "unknown".to_string(), |code| code.to_string());

        anyhow::bail!(
            "{} {script_name} script failed with exit code: {exit_code}",
            spec.name
        );
    }

    Ok(())
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    /// Test that the doctor script executes and streams output
    /// Note: The script may fail with non-zero exit code in test environment
    /// (e.g., plugin not loaded), or the shell may not be available in CI
    #[test]
    fn test_run_zsh_doctor_streaming() {
        // An empty directory keeps the script from loading the `.zshrc` of the
        // person who runs the tests
        let fixture = tempfile::tempdir().unwrap();
        // SAFETY: No other test reads or writes these variables
        unsafe {
            std::env::set_var("WISSETTY_SKIP_INTERACTIVE", "1");
            std::env::set_var("ZDOTDIR", fixture.path());
        }

        let actual = Shell::Zsh.run_doctor();

        // SAFETY: No other test reads or writes these variables
        unsafe {
            std::env::remove_var("WISSETTY_SKIP_INTERACTIVE");
            std::env::remove_var("ZDOTDIR");
        }

        if let Err(error) = actual {
            let actual = error.to_string();
            assert!(
                actual.contains("exit code") || actual.contains("Failed to execute"),
                "Unexpected error: {actual}"
            );
        }
    }
}
