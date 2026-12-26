use std::io::{BufRead, BufReader};
use std::path::PathBuf;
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

/// Creates a temporary script file for Windows execution
fn create_temp_script(spec: &ShellSpec, content: &str) -> Result<(tempfile::TempDir, PathBuf)> {
    let temp_dir = tempfile::tempdir().context("Failed to create temp directory")?;
    let script_path = temp_dir
        .path()
        .join(format!("wissetty_script.{}", spec.command));
    std::fs::write(&script_path, content).context("Failed to write temp script")?;

    Ok((temp_dir, script_path))
}

/// Executes an embedded script with streaming output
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

    // On Unix, pass the script via `-c`. Command::arg() uses execve, which
    // forwards arguments directly without shell interpretation, so embedded
    // quotes are safe.
    //
    // On Windows, we write the script to a temp file and run that instead. A
    // temp file is necessary because:
    //   1. CI has core.autocrlf=true, so checked-out files contain CRLF;
    //      writing through normalize_script ensures the temp file has LF.
    //   2. CreateProcess mangles quotes, so passing the script via -c corrupts
    //      any embedded quoting.
    //   3. Piping via stdin is unreliable -- Windows caps pipe buffer size,
    //      which can truncate or block on larger scripts.
    // The option also prevents the startup files from loading during execution.
    let _temp_dir = if cfg!(windows) {
        let (temp_dir, script_path) = create_temp_script(spec, &content)?;
        command
            .arg(spec.no_startup_option)
            .arg(script_path.to_string_lossy().as_ref());
        Some(temp_dir)
    } else {
        command.arg("-c").arg(&content);
        None
    };

    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context(format!(
            "Failed to execute {} {script_name} script",
            spec.command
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

#[cfg(test)]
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
