//! Setup of the PowerShell integration.
//!
//! PowerShell itself knows its version, the path of its profile and its
//! execution policy, so setup asks it.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use anyhow::{Context, Result};
use bstr::ByteSlice;

use super::ShellSpec;
use super::setup::{SetupOptions, SetupResult, setup_file};

/// Oldest version that the plugin supports.
const MINIMUM_VERSION: (u32, u32) = (7, 4);

/// Prints the version, the profile of the current user for the console and the
/// effective execution policy, each on its own line.
const QUERY: &str = "[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); \
     \"$($PSVersionTable.PSVersion)\"; $PROFILE.CurrentUserCurrentHost; \
     \"$(Get-ExecutionPolicy)\"";

/// What PowerShell reports about itself.
#[derive(Debug, PartialEq, Eq)]
struct PowerShellInfo {
    profile: PathBuf,
    policy: String,
}

impl PowerShellInfo {
    /// Starts PowerShell without its profile and reads its answer.
    fn query(spec: &ShellSpec) -> Result<Self> {
        let output = Command::new(spec.command)
            .args(spec.script_arguments)
            .arg(QUERY)
            .stdin(Stdio::null())
            .output()
            .context(format!(
                "Failed to run {}{}",
                spec.command, spec.install_hint
            ))?;
        Self::parse(&output.stdout.to_str_lossy(), spec)
    }

    /// Reads the answer of PowerShell.
    ///
    /// # Errors
    ///
    /// Returns error if the answer is incomplete or the version is too old
    fn parse(output: &str, spec: &ShellSpec) -> Result<Self> {
        let mut lines = output.lines().map(str::trim);
        let (Some(version), Some(profile), Some(policy)) =
            (lines.next(), lines.next(), lines.next())
        else {
            anyhow::bail!("Unexpected answer of {}: {output}", spec.command);
        };

        let mut numbers = version.split('.').map_while(|part| part.parse().ok());
        let found = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0));
        if found < MINIMUM_VERSION {
            anyhow::bail!("Found PowerShell {version}{}", spec.install_hint);
        }
        Ok(Self { profile: profile.into(), policy: policy.to_string() })
    }

    /// Explains an execution policy that keeps PowerShell from reading the
    /// profile.
    fn policy_warning(&self) -> Option<String> {
        ["Restricted", "AllSigned"]
            .contains(&self.policy.as_str())
            .then(|| {
                format!(
                    "The execution policy {} keeps PowerShell from loading your profile. \
                     To allow it, run: Set-ExecutionPolicy -Scope CurrentUser RemoteSigned",
                    self.policy
                )
            })
    }
}

/// Adds the plugin to the profile that PowerShell reports.
///
/// # Arguments
///
/// * `spec` - The description of PowerShell
/// * `options` - Choices made during setup
///
/// # Errors
///
/// Returns error if PowerShell is missing or too old, or if the profile cannot
/// be changed
pub(super) fn setup(spec: &ShellSpec, options: &SetupOptions) -> Result<SetupResult> {
    let info = PowerShellInfo::query(spec)?;
    let mut result = setup_file(spec, &info.profile, options)?;
    result.warning = info.policy_warning();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::shell::Shell;

    fn info_fixture(policy: &str) -> PowerShellInfo {
        PowerShellInfo {
            profile: PathBuf::from("/home/ą b/profile.ps1"),
            policy: policy.to_string(),
        }
    }

    #[test]
    fn test_parse() {
        let fixture = "7.4.22\r\n/home/ą b/profile.ps1\r\nRemoteSigned\r\n";
        let actual = PowerShellInfo::parse(fixture, Shell::PowerShell.spec()).unwrap();
        let expected = info_fixture("RemoteSigned");
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_parse_versions() {
        let fixture = ["5.1.22621.1", "7.3.9", "7.4.0-rc.1", "7.10.0", "8.0.0"];
        let actual = fixture.map(|version| {
            let output = format!("{version}\nprofile.ps1\nBypass\n");
            PowerShellInfo::parse(&output, Shell::PowerShell.spec()).is_ok()
        });
        let expected = [false, false, true, true, true];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_old_version_names_the_required_one() {
        let actual = PowerShellInfo::parse("7.3.9\np\nBypass", Shell::PowerShell.spec())
            .unwrap_err()
            .to_string();
        let expected = "Found PowerShell 7.3.9. PowerShell 7.4 or later is required: \
                        https://aka.ms/powershell";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_policy_warning() {
        let fixture = [
            "Restricted",
            "AllSigned",
            "RemoteSigned",
            "Unrestricted",
            "Bypass",
        ];
        let actual = fixture.map(|policy| info_fixture(policy).policy_warning().is_some());
        let expected = [true, true, false, false, false];
        assert_eq!(actual, expected);
    }
}
