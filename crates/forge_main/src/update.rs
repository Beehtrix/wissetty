use std::path::Path;

const HOMEBREW: &str = "brew update && brew upgrade wissetty";
const NPM: &str = "npm install -g @wissetty/cli@latest";
const INSTALLER: &str =
    "curl -fsSL https://raw.githubusercontent.com/aigent-ist/wissetty/main/scripts/install.sh | sh";
const RELEASES: &str = "https://github.com/aigent-ist/wissetty/releases";

/// Explains how to update this installation. Nothing is checked or downloaded.
///
/// Homebrew and npm are recognized by the location of the binary. For every
/// other location all the ways to update are listed.
///
/// # Arguments
///
/// * `executable` - Path of the running binary with symbolic links resolved
pub fn update_instructions(executable: &Path) -> String {
    let directories: Vec<_> = executable
        .iter()
        .map(|part| part.to_string_lossy())
        .collect();
    let is_inside = |parent: &str, child: &str| {
        directories
            .iter()
            .zip(directories.iter().skip(1))
            .any(|(first, second)| first == parent && second == child)
    };

    if is_inside("Cellar", "wissetty") {
        format!("Installed with Homebrew. To update, run:\n  {HOMEBREW}")
    } else if is_inside("node_modules", "@wissetty") {
        format!("Installed with npm. To update, run:\n  {NPM}")
    } else {
        format!(
            "To update, use the way you installed it:\n  \
             Installer  {INSTALLER}\n  \
             Homebrew   {HOMEBREW}\n  \
             npm        {NPM}\n  \
             Download   {RELEASES}\n  \
             Source     git pull && cargo install --locked --path crates/forge_main"
        )
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_homebrew_installation_shows_only_homebrew() {
        let fixture = [
            "/opt/homebrew/Cellar/wissetty/1.0.0/bin/wissetty",
            "/home/linuxbrew/.linuxbrew/Cellar/wissetty/1.0.0/bin/wissetty",
        ];

        for path in fixture {
            let actual = update_instructions(Path::new(path));
            let expected =
                "Installed with Homebrew. To update, run:\n  brew update && brew upgrade wissetty";
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_npm_installation_shows_only_npm() {
        // npm that comes from Homebrew has its packages outside of the Cellar
        let fixture = Path::new(
            "/opt/homebrew/lib/node_modules/@wissetty/cli/node_modules/@wissetty/cli-darwin-arm64/wissetty",
        );

        let actual = update_instructions(fixture);

        let expected = "Installed with npm. To update, run:\n  npm install -g @wissetty/cli@latest";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_other_installation_shows_every_way() {
        let fixture = Path::new("/home/user/.local/bin/wissetty");

        let actual = update_instructions(fixture);

        let expected = "\
To update, use the way you installed it:
  Installer  curl -fsSL https://raw.githubusercontent.com/aigent-ist/wissetty/main/scripts/install.sh | sh
  Homebrew   brew update && brew upgrade wissetty
  npm        npm install -g @wissetty/cli@latest
  Download   https://github.com/aigent-ist/wissetty/releases
  Source     git pull && cargo install --locked --path crates/forge_main";
        assert_eq!(actual, expected);
    }
}
