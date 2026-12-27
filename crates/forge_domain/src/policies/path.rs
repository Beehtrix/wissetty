use std::path::{Component, Path, PathBuf};

/// Returns `path` as an absolute path without `.` and `..`. Symbolic links are
/// not followed and the file does not have to exist.
///
/// # Arguments
/// * `path` - The path as it was written, relative to `cwd` or absolute
/// * `cwd` - The current directory
pub fn absolute_path(path: &Path, cwd: &Path) -> PathBuf {
    let mut absolute = PathBuf::new();
    for component in cwd.join(path).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                absolute.pop();
            }
            component => absolute.push(component),
        }
    }
    absolute
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn test_absolute_path_is_the_same_for_every_spelling() {
        let fixture = [
            "src/a.rs",
            "./src/a.rs",
            "docs/../src/a.rs",
            "/w/src/a.rs",
            "/w/./docs/../src/a.rs",
        ];

        let actual = fixture.map(|path| absolute_path(Path::new(path), Path::new("/w")));

        let expected = fixture.map(|_| PathBuf::from("/w/src/a.rs"));
        assert_eq!(actual, expected);
    }

    #[test]
    fn test_absolute_path_stops_at_the_root() {
        let actual = absolute_path(Path::new("../../../etc/passwd"), Path::new("/w"));
        let expected = PathBuf::from("/etc/passwd");
        assert_eq!(actual, expected);
    }
}
