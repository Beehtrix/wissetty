use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

use anyhow::Context as _;

/// Replaces a file with secrets in one step: writes a temporary file next to
/// it and renames that. An interrupted write or a parallel read never leaves
/// or sees a part of the file. On Unix only the owner can read the file
/// (`0o600`), from its creation on. If `path` is a link, the link stays and
/// the file it points to is replaced.
///
/// Blocks the thread, so async code has to call it with `spawn_blocking`.
///
/// # Arguments
/// * `path` - The file to replace. Missing parent directories are created
/// * `content` - The new content of the file
///
/// # Errors
///
/// Fails when the file cannot be written or renamed. An existing file is
/// unchanged then.
pub fn replace_private_file(path: &Path, content: &[u8]) -> anyhow::Result<()> {
    // Keep a link and replace the file it points to
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let dir = target.parent().unwrap_or(Path::new("."));
    let failed = || format!("Failed to write {}", target.display());

    let mut prefix = OsString::from(path.file_name().unwrap_or_default());
    prefix.push(".");

    std::fs::create_dir_all(dir).with_context(failed)?;
    let mut file = tempfile::Builder::new()
        .prefix(&prefix)
        .tempfile_in(dir)
        .with_context(failed)?;
    file.write_all(content).with_context(failed)?;
    file.as_file().sync_all().with_context(failed)?;
    file.persist(&target).with_context(failed)?;
    Ok(())
}
