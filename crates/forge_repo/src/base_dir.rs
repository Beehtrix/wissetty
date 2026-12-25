use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::database::copy_database;

/// Database file name from before the rename.
const LEGACY_DATABASE: &str = ".forge.db";

/// Files that get a new name in the copy.
const RENAMED: [(&str, &str); 3] = [
    (LEGACY_DATABASE, ".wissetty.db"),
    (".forge.toml", ".wissetty.toml"),
    (".forge_history", ".wissetty_history"),
];

/// Entries left out of the copy: logs and caches are recreated on demand, and
/// the SQLite side files are already merged into the copied database.
const SKIPPED: [&str; 4] = ["logs", "cache", ".forge.db-wal", ".forge.db-shm"];

/// Copies a base directory from before the rename to a new location, giving
/// its files their current names. The source is never modified.
///
/// The copy is built next to `to` and renamed at the end, so a failure leaves
/// no partial directory behind. The source may be in use: the database is
/// copied from a consistent snapshot.
///
/// # Arguments
/// * `from` - Directory to copy
/// * `to` - Directory to create
///
/// # Errors
/// Returns an error if `to` already exists or if anything cannot be copied.
pub fn copy_base_dir(from: &Path, to: &Path) -> Result<()> {
    if to.symlink_metadata().is_ok() {
        anyhow::bail!("Target directory {} already exists", to.display());
    }
    let parent = to
        .parent()
        .with_context(|| format!("{} has no parent directory", to.display()))?;

    let staging = tempfile::Builder::new()
        .prefix(".wissetty-migrate-")
        .tempdir_in(parent)
        .with_context(|| format!("Failed to create a directory in {}", parent.display()))?;
    // Permissions are set on a nested directory, so that the staging one stays
    // accessible for the cleanup
    let copy = staging.path().join("copy");
    fs::create_dir(&copy)?;

    for entry in read_dir(from)? {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if SKIPPED.contains(&name.as_ref()) {
            continue;
        }

        let target = RENAMED
            .iter()
            .find(|(old, _)| *old == name)
            .map(|(_, new)| copy.join(new))
            .unwrap_or_else(|| copy.join(entry.file_name()));

        if name == LEGACY_DATABASE {
            copy_database(&entry.path(), &target)?;
            copy_permissions(&entry.path(), &target)?;
        } else {
            copy_entry(&entry.path(), &target)?;
        }
    }
    copy_permissions(from, &copy)?;

    fs::rename(&copy, to).with_context(|| format!("Failed to create {}", to.display()))
}

/// Copies a file, a symbolic link or a directory with its contents. Other
/// entries, such as sockets, are skipped.
fn copy_entry(from: &Path, to: &Path) -> Result<()> {
    #[cfg(unix)]
    if from.is_symlink() {
        // Links are kept as they are, since they may point anywhere
        return fs::read_link(from)
            .and_then(|target| std::os::unix::fs::symlink(target, to))
            .with_context(|| format!("Failed to copy {}", from.display()));
    }

    if from.is_dir() {
        fs::create_dir(to).with_context(|| format!("Failed to create {}", to.display()))?;
        for entry in read_dir(from)? {
            copy_entry(&entry.path(), &to.join(entry.file_name()))?;
        }
        copy_permissions(from, to)?;
    } else if from.is_file() {
        // Also copies the permissions
        fs::copy(from, to).with_context(|| format!("Failed to copy {}", from.display()))?;
    }

    Ok(())
}

fn read_dir(path: &Path) -> Result<Vec<fs::DirEntry>> {
    fs::read_dir(path)
        .and_then(|entries| entries.collect())
        .with_context(|| format!("Failed to read {}", path.display()))
}

fn copy_permissions(from: &Path, to: &Path) -> Result<()> {
    fs::metadata(from)
        .and_then(|metadata| fs::set_permissions(to, metadata.permissions()))
        .with_context(|| format!("Failed to set permissions of {}", to.display()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use diesel::prelude::*;
    use pretty_assertions::assert_eq;

    use super::*;
    use crate::database::{DatabasePool, PoolConfig};

    /// Creates a base directory as the old version leaves it, and returns the
    /// home directory containing it together with its path.
    fn fixture_base_dir() -> (tempfile::TempDir, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let from = home.path().join(".forge");
        for (path, content) in [
            (".forge.toml", "max_read_lines = 7"),
            (".forge_history", "hello"),
            (".credentials.json", "[]"),
            ("skills/demo/SKILL.md", "demo"),
            ("logs/forge.log.2026-01-01", "log"),
            ("cache/models", "cache"),
        ] {
            let path = from.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        (home, from)
    }

    fn list(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn test_copy_base_dir_renames_files_and_keeps_source() {
        let (home, from) = fixture_base_dir();
        let before = list(&from);
        let to = home.path().join(".wissetty");

        copy_base_dir(&from, &to).unwrap();

        let actual = (list(&to), list(&from), list(home.path()));
        let expected = (
            [
                ".credentials.json",
                ".wissetty.toml",
                ".wissetty_history",
                "skills",
            ]
            .map(String::from)
            .to_vec(),
            before,
            [".forge", ".wissetty"].map(String::from).to_vec(),
        );
        assert_eq!(actual, expected);

        let actual = fs::read_to_string(to.join("skills/demo/SKILL.md")).unwrap();
        let expected = "demo";
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_copy_base_dir_refuses_existing_target() {
        let (home, from) = fixture_base_dir();
        let to = home.path().join(".wissetty");
        fs::create_dir(&to).unwrap();

        let actual = copy_base_dir(&from, &to);

        assert!(actual.is_err());
        assert_eq!(list(&to), Vec::<String>::new());
    }

    #[test]
    fn test_copy_base_dir_leaves_nothing_after_failure() {
        let (home, from) = fixture_base_dir();
        // Not a database, so copying it fails
        fs::write(from.join(".forge.db"), "x".repeat(4096)).unwrap();

        let actual = copy_base_dir(&from, &home.path().join(".wissetty"));

        assert!(actual.is_err());
        let expected = vec![".forge".to_string()];
        assert_eq!(list(home.path()), expected);
    }

    #[test]
    fn test_copy_base_dir_copies_database_in_use() {
        let (home, from) = fixture_base_dir();
        let to = home.path().join(".wissetty");
        // The pool stays open, so the row is still in the write-ahead log
        let pool = DatabasePool::try_from(PoolConfig::new(from.join(".forge.db"))).unwrap();
        diesel::sql_query(
            "INSERT INTO conversations (conversation_id, workspace_id, created_at) \
             VALUES ('id', 1, '2026-01-01 00:00:00')",
        )
        .execute(&mut pool.get_connection().unwrap())
        .unwrap();
        assert!(from.join(".forge.db-wal").metadata().unwrap().len() > 0);

        copy_base_dir(&from, &to).unwrap();

        let copy = DatabasePool::try_from(PoolConfig::new(to.join(".wissetty.db"))).unwrap();
        let actual: i64 = crate::database::schema::conversations::table
            .count()
            .get_result(&mut copy.get_connection().unwrap())
            .unwrap();
        let expected = 1;
        assert_eq!(actual, expected);
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_base_dir_keeps_permissions_and_links() {
        use std::os::unix::fs::PermissionsExt;
        let (home, from) = fixture_base_dir();
        let to = home.path().join(".wissetty");
        fs::set_permissions(
            from.join(".credentials.json"),
            fs::Permissions::from_mode(0o600),
        )
        .unwrap();
        std::os::unix::fs::symlink("/somewhere/else", from.join("agents")).unwrap();

        copy_base_dir(&from, &to).unwrap();

        let mode = fs::metadata(to.join(".credentials.json"))
            .unwrap()
            .permissions()
            .mode();
        let actual = (mode & 0o777, fs::read_link(to.join("agents")).unwrap());
        let expected = (0o600, PathBuf::from("/somewhere/else"));
        assert_eq!(actual, expected);
    }
}
