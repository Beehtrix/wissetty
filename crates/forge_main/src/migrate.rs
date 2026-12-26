use std::path::Path;

use anyhow::{Context, Result};
use forge_api::copy_base_dir;
use forge_config::ConfigReader;
use forge_domain::{TitleFormat, env_var};

use crate::title_display::TitleDisplayExt;

/// Copies the base directory from before the rename to `~/.wissetty` and
/// prints what was done. The old directory is left untouched.
///
/// Has to run before the application starts up, because logs and the database
/// are created in the old directory as long as the new one does not exist.
///
/// # Errors
/// Returns an error if there is no old directory, if the new one already
/// exists, or if the copy fails.
pub fn migrate_config() -> Result<()> {
    let home = dirs::home_dir().context("Could not determine home directory")?;
    copy_legacy_dir(&home, |title| println!("{}", title.display()))?;

    if env_var("WISSETTY_CONFIG").is_some() {
        let title = TitleFormat::warning(format!(
            "{} is not used while WISSETTY_CONFIG or FORGE_CONFIG is set",
            ConfigReader::default_base_path(&home).display()
        ));
        println!("{}", title.display());
    }

    Ok(())
}

/// Copies the old base directory in `home` to the new location and passes each
/// message for the user to `report`.
fn copy_legacy_dir(home: &Path, mut report: impl FnMut(TitleFormat)) -> Result<()> {
    let new = ConfigReader::default_base_path(home);
    let Some(legacy) = ConfigReader::legacy_base_path(home) else {
        anyhow::bail!(
            "No ForgeCode directory found in {} — nothing to migrate",
            home.display()
        );
    };

    if new.symlink_metadata().is_ok() {
        anyhow::bail!(
            "Target directory {} already exists — remove it first or migrate manually",
            new.display()
        );
    }

    report(TitleFormat::info(format!("Copying {}", legacy.display())));
    let collisions = copy_base_dir(&legacy, &new)?;

    report(TitleFormat::info("Migration Completed").sub_title(format!(
        "{} → {}",
        legacy.display(),
        new.display()
    )));
    report(TitleFormat::info(format!(
        "{} was not changed. Logs and caches were not copied",
        legacy.display()
    )));
    for (old_name, new_name) in collisions {
        report(TitleFormat::warning(format!(
            "{} contains both {new_name} and {old_name}. Both were copied under their own names, and Wissetty uses {new_name}",
            legacy.display()
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pretty_assertions::assert_eq;

    use super::*;

    /// Creates a home directory with the given files in `.forge`.
    fn fixture_home(files: &[(&str, &str)]) -> tempfile::TempDir {
        let home = tempfile::tempdir().unwrap();
        let legacy = home.path().join(".forge");
        fs::create_dir(&legacy).unwrap();
        for (name, content) in files {
            fs::write(legacy.join(name), content).unwrap();
        }
        home
    }

    #[test]
    fn test_copy_legacy_dir_reports_collision() {
        let fixture = fixture_home(&[(".forge.toml", "old"), (".wissetty.toml", "new")]);

        let mut actual = Vec::new();
        copy_legacy_dir(fixture.path(), |title| actual.push(title.title)).unwrap();

        let legacy = fixture.path().join(".forge").display().to_string();
        let expected = vec![
            format!("Copying {legacy}"),
            "Migration Completed".to_string(),
            format!("{legacy} was not changed. Logs and caches were not copied"),
            format!(
                "{legacy} contains both .wissetty.toml and .forge.toml. Both were copied under their own names, and Wissetty uses .wissetty.toml"
            ),
        ];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_copy_legacy_dir_fails_without_source() {
        let fixture = tempfile::tempdir().unwrap();

        let actual = copy_legacy_dir(fixture.path(), |_| {});

        assert!(actual.is_err());
        assert!(!fixture.path().join(".wissetty").exists());
    }

    #[test]
    fn test_copy_legacy_dir_fails_when_target_exists() {
        let fixture = fixture_home(&[(".forge.toml", "old")]);
        let target = fixture.path().join(".wissetty");
        fs::create_dir(&target).unwrap();

        let actual = copy_legacy_dir(fixture.path(), |_| {});

        assert!(actual.is_err());
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }
}
