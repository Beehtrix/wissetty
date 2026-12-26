use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::database::copy_database;

/// Database file name from before the rename.
const LEGACY_DATABASE: &str = ".forge.db";

/// Current database file name.
const DATABASE: &str = ".wissetty.db";

/// Files that get a new name in the copy, unless that name is already taken.
const RENAMED: [(&str, &str); 3] = [
    (LEGACY_DATABASE, DATABASE),
    (".forge.toml", ".wissetty.toml"),
    (".forge_history", ".wissetty_history"),
];

/// Entries left out of the copy: logs, caches and the files of built-in skills
/// are recreated on demand, and the SQLite side files are already merged into
/// the copied database.
const SKIPPED: [&str; 7] = [
    "logs",
    "cache",
    "builtin_skills",
    ".forge.db-wal",
    ".forge.db-shm",
    ".wissetty.db-wal",
    ".wissetty.db-shm",
];

/// Copies a base directory from before the rename to a new location, giving
/// its files their current names. The source is never modified.
///
/// The copy is built next to `to` and renamed at the end, so a failure leaves
/// no partial directory behind. Until then only the current user can access it,
/// because the source may protect its files only by the permissions of the
/// directory. The source may be in use: the databases are copied from a
/// consistent snapshot.
///
/// When the source holds a file under both its old and its current name, both
/// keep their name in the copy, since the application reads the current one.
/// The old names of such files are returned together with the current ones.
///
/// # Arguments
/// * `from` - Directory to copy
/// * `to` - Directory to create
///
/// # Errors
/// Returns an error if `to` already exists or if anything cannot be copied.
pub fn copy_base_dir(from: &Path, to: &Path) -> Result<Vec<(&'static str, &'static str)>> {
    if to.symlink_metadata().is_ok() {
        anyhow::bail!("Target directory {} already exists", to.display());
    }
    let parent = to
        .parent()
        .with_context(|| format!("{} has no parent directory", to.display()))?;

    let staging = staging_dir(parent)?;
    // Permissions are set on a nested directory, so that the staging one stays
    // accessible for the cleanup
    let copy = staging.path().join("copy");
    fs::create_dir(&copy)?;

    // The same listing decides about the names and is copied, so a file created
    // in the meantime cannot be overwritten
    let entries = read_dir(from)?;
    let is_present = |name: &str| entries.iter().any(|entry| entry.file_name() == name);
    let collisions: Vec<_> = RENAMED
        .into_iter()
        .filter(|(old, new)| is_present(old) && is_present(new))
        .collect();

    for entry in &entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if SKIPPED.contains(&name.as_ref()) {
            continue;
        }

        let target = RENAMED
            .iter()
            .filter(|renamed| !collisions.contains(renamed))
            .find(|(old, _)| *old == name)
            .map(|(_, new)| copy.join(new))
            .unwrap_or_else(|| copy.join(entry.file_name()));

        if (name == LEGACY_DATABASE || name == DATABASE) && entry.path().is_file() {
            copy_database(&entry.path(), &target)?;
            copy_permissions(&entry.path(), &target)?;
        } else {
            copy_entry(&entry.path(), &target)?;
        }
    }
    copy_permissions(from, &copy)?;

    fs::rename(&copy, to).with_context(|| format!("Failed to create {}", to.display()))?;

    Ok(collisions)
}

/// Creates a temporary directory in `parent` that only the current user can
/// access.
fn staging_dir(parent: &Path) -> Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(".wissetty-migrate-");
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    builder
        .tempdir_in(parent)
        .with_context(|| format!("Failed to create a directory in {}", parent.display()))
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
        fs::copy(from, to).with_context(|| format!("Failed to copy {}", from.display()))?;
        copy_permissions(from, to)?;
    }

    Ok(())
}

fn read_dir(path: &Path) -> Result<Vec<fs::DirEntry>> {
    fs::read_dir(path)
        .and_then(|entries| entries.collect())
        .with_context(|| format!("Failed to read {}", path.display()))
}

/// Gives `to` the permissions of `from`. The group loses its access when `to`
/// belongs to another group that cannot be changed.
fn copy_permissions(from: &Path, to: &Path) -> Result<()> {
    let context = || format!("Failed to set permissions of {}", to.display());
    let metadata = fs::metadata(from).with_context(context)?;
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut permissions = metadata.permissions();

    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt, chown};
        let is_other_group = fs::metadata(to).with_context(context)?.gid() != metadata.gid();
        if is_other_group && chown(to, None, Some(metadata.gid())).is_err() {
            permissions.set_mode(permissions.mode() & !0o070);
        }
    }

    fs::set_permissions(to, permissions).with_context(context)
}

#[cfg(test)]
mod tests {
    use std::hash::{DefaultHasher, Hash, Hasher};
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
            ("builtin_skills/demo/run.sh", "echo"),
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

    /// Adds a conversation to the database at `path`, creating it if needed.
    /// The row stays in the write-ahead log while the returned pool is open.
    fn fixture_database(path: &Path, id: &str) -> DatabasePool {
        let pool = DatabasePool::try_from(PoolConfig::new(path.to_path_buf())).unwrap();
        diesel::sql_query(
            "INSERT INTO conversations (conversation_id, workspace_id, created_at) \
             VALUES (?, 1, '2026-01-01 00:00:00')",
        )
        .bind::<diesel::sql_types::Text, _>(id)
        .execute(&mut pool.get_connection().unwrap())
        .unwrap();
        pool
    }

    /// Creates a base directory with a database left by an interrupted process,
    /// whose only row is in the write-ahead log.
    fn fixture_interrupted(home: &Path, side_files: &[&str]) -> PathBuf {
        let live = home.join("live.db");
        let pool = fixture_database(&live, "id");
        let from = home.join(".forge");
        fs::create_dir(&from).unwrap();
        for suffix in ["", "-wal"].iter().chain(side_files) {
            fs::copy(
                home.join(format!("live.db{suffix}")),
                from.join(format!(".forge.db{suffix}")),
            )
            .unwrap();
        }
        drop(pool);
        from
    }

    fn conversations(database: PathBuf) -> Vec<String> {
        let pool = DatabasePool::try_from(PoolConfig::new(database)).unwrap();
        crate::database::schema::conversations::table
            .select(crate::database::schema::conversations::conversation_id)
            .load(&mut pool.get_connection().unwrap())
            .unwrap()
    }

    /// Returns the names of the files in `dir` with a hash of their contents.
    fn fingerprint(dir: &Path) -> Vec<(String, u64)> {
        list(dir)
            .into_iter()
            .map(|name| {
                let mut hasher = DefaultHasher::new();
                fs::read(dir.join(&name)).unwrap().hash(&mut hasher);
                (name, hasher.finish())
            })
            .collect()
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
        let _pool = fixture_database(&from.join(".forge.db"), "id");
        assert!(from.join(".forge.db-wal").metadata().unwrap().len() > 0);

        copy_base_dir(&from, &to).unwrap();

        let actual = conversations(to.join(".wissetty.db"));
        let expected = vec!["id".to_string()];
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_copy_base_dir_keeps_interrupted_database_unchanged() {
        for side_files in [["-shm"].as_slice(), &[]] {
            let home = tempfile::tempdir().unwrap();
            let from = fixture_interrupted(home.path(), side_files);
            let to = home.path().join(".wissetty");
            let before = fingerprint(&from);

            copy_base_dir(&from, &to).unwrap();

            let actual = (fingerprint(&from), list(&to));
            let expected = (before, vec![".wissetty.db".to_string()]);
            assert_eq!(actual, expected);

            let actual = conversations(to.join(".wissetty.db"));
            let expected = vec!["id".to_string()];
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn test_copy_base_dir_keeps_closed_database_unchanged() {
        let home = tempfile::tempdir().unwrap();
        let from = home.path().join(".forge");
        drop(fixture_database(&from.join(".forge.db"), "id"));
        let before = fingerprint(&from);

        copy_base_dir(&from, &home.path().join(".wissetty")).unwrap();

        let actual = fingerprint(&from);
        let expected = before;
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_copy_base_dir_keeps_both_names() {
        let (home, from) = fixture_base_dir();
        let to = home.path().join(".wissetty");
        fs::write(from.join(".wissetty.toml"), "max_read_lines = 9").unwrap();
        fs::write(from.join(".wissetty_history"), "new").unwrap();
        let _old = fixture_database(&from.join(".forge.db"), "old");
        let _new = fixture_database(&from.join(".wissetty.db"), "new");

        let actual = copy_base_dir(&from, &to).unwrap();
        let expected = RENAMED.to_vec();
        assert_eq!(actual, expected);

        let actual = [
            ".forge.toml",
            ".wissetty.toml",
            ".forge_history",
            ".wissetty_history",
        ]
        .map(|name| fs::read_to_string(to.join(name)).unwrap());
        let expected = ["max_read_lines = 7", "max_read_lines = 9", "hello", "new"];
        assert_eq!(actual, expected.map(String::from));

        let actual = list(&to);
        let expected = [
            ".credentials.json",
            ".forge.db",
            ".forge.toml",
            ".forge_history",
            ".wissetty.db",
            ".wissetty.toml",
            ".wissetty_history",
            "skills",
        ];
        assert_eq!(actual, expected.map(String::from));

        let actual = [".forge.db", ".wissetty.db"].map(|name| conversations(to.join(name)));
        let expected = [vec!["old".to_string()], vec!["new".to_string()]];
        assert_eq!(actual, expected);
    }

    #[cfg(unix)]
    #[test]
    fn test_staging_dir_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let fixture = tempfile::tempdir().unwrap();

        let staging = staging_dir(fixture.path()).unwrap();

        let actual = fs::metadata(staging.path()).unwrap().permissions().mode() & 0o777;
        let expected = 0o700;
        assert_eq!(actual, expected);
    }

    #[cfg(unix)]
    #[test]
    fn test_copy_base_dir_keeps_permissions_and_links() {
        use std::os::unix::fs::PermissionsExt;
        let (home, from) = fixture_base_dir();
        let to = home.path().join(".wissetty");
        for (path, mode) in [(".credentials.json", 0o600), ("", 0o700)] {
            fs::set_permissions(from.join(path), fs::Permissions::from_mode(mode)).unwrap();
        }
        std::os::unix::fs::symlink("/somewhere/else", from.join("agents")).unwrap();

        copy_base_dir(&from, &to).unwrap();

        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let actual = (
            mode(&to.join(".credentials.json")),
            mode(&to),
            fs::read_link(to.join("agents")).unwrap(),
        );
        let expected = (0o600, 0o700, PathBuf::from("/somewhere/else"));
        assert_eq!(actual, expected);
    }
}
