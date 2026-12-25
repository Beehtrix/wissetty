use handlebars::Handlebars;
use include_dir::{Dir, DirEntry, File};

/// Prefix of the embedded template names.
const PREFIX: &str = "wissetty-";

/// Prefix the embedded templates had before the rename. Custom agents may
/// still include them by these names.
const LEGACY_PREFIX: &str = "forge-";

/// Returns an iterator over all files embedded in `dir`, recursively
/// descending into subdirectories.
pub fn files(dir: &'static Dir<'static>) -> impl Iterator<Item = &'static File<'static>> {
    dir.entries().iter().flat_map(walk_entry)
}

fn walk_entry(
    entry: &'static DirEntry<'static>,
) -> Box<dyn Iterator<Item = &'static File<'static>>> {
    match entry {
        DirEntry::File(f) => Box::new(std::iter::once(f)),
        DirEntry::Dir(d) => Box::new(d.entries().iter().flat_map(walk_entry)),
    }
}

/// Registers all files in `dir` (recursively) as Handlebars templates.
///
/// Template names match the relative file path as returned by
/// [`File::path`] (e.g. `wissetty-system-prompt.md`). Every `wissetty-`
/// template is also registered under its former `forge-` name. Panics if any
/// file path is not valid UTF-8, if any file content is not valid UTF-8, or if
/// template parsing fails.
pub fn register_templates(hb: &mut Handlebars<'_>, dir: &'static Dir<'static>) {
    for file in files(dir) {
        let name = file.path().to_str().unwrap_or_else(|| {
            panic!(
                "embedded template path '{:?}' is not valid UTF-8",
                file.path()
            )
        });
        let content = file
            .contents_utf8()
            .unwrap_or_else(|| panic!("embedded template '{}' is not valid UTF-8", name));
        hb.register_template_string(name, content)
            .unwrap_or_else(|e| panic!("failed to register template '{}': {}", name, e));
        if let Some(rest) = name.strip_prefix(PREFIX) {
            let legacy = format!("{LEGACY_PREFIX}{rest}");
            hb.register_template_string(&legacy, content)
                .unwrap_or_else(|e| panic!("failed to register template '{}': {}", legacy, e));
        }
    }
}
