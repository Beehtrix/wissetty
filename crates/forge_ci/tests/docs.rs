use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

use pretty_assertions::assert_eq;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Lists the README and every page in `docs/`, relative to the repository.
fn pages() -> Vec<PathBuf> {
    let mut pages: Vec<PathBuf> = fs::read_dir(root().join("docs"))
        .unwrap()
        .map(|entry| Path::new("docs").join(entry.unwrap().file_name()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    pages.push(PathBuf::from("README.md"));
    pages.sort();
    pages
}

/// Lists the decision records and the contributing guide that links to them.
fn project_pages() -> Vec<PathBuf> {
    let mut pages: Vec<PathBuf> = fs::read_dir(root().join("docs/decisions"))
        .unwrap()
        .map(|entry| Path::new("docs/decisions").join(entry.unwrap().file_name()))
        .collect();
    pages.push(PathBuf::from("CONTRIBUTING.md"));
    pages.sort();
    pages
}

/// Returns the lines of a page outside fenced code blocks.
fn prose(markdown: &str) -> Vec<&str> {
    let mut fenced = false;
    markdown
        .lines()
        .filter(|line| {
            let fence = line.trim_start().starts_with("```");
            fenced ^= fence;
            !fenced && !fence
        })
        .collect()
}

/// Returns the anchors that GitHub creates for the headings of a page.
fn anchors(markdown: &str) -> HashSet<String> {
    let mut seen = HashMap::<String, usize>::new();
    prose(markdown)
        .into_iter()
        .filter(|line| line.trim_start_matches('#').starts_with(' ') && line.starts_with('#'))
        .map(|line| {
            let slug: String = line
                .trim_start_matches('#')
                .trim()
                .to_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect();
            let count = seen.entry(slug.clone()).or_default();
            *count += 1;
            match *count {
                1 => slug,
                n => format!("{slug}-{}", n - 1),
            }
        })
        .collect()
}

/// Returns the targets of the inline links in a page, without code spans.
fn links(markdown: &str) -> Vec<String> {
    prose(markdown)
        .into_iter()
        .flat_map(|line| {
            let text: String = line.split('`').step_by(2).collect();
            text.split("](")
                .skip(1)
                .filter_map(|rest| rest.split(')').next().map(str::to_string))
                .collect::<Vec<_>>()
        })
        .filter(|link| !link.contains("://") && !link.starts_with("mailto:"))
        .collect()
}

/// Resolves `..` in a relative path without reading the file system.
fn normalize(path: &Path) -> PathBuf {
    path.components()
        .fold(PathBuf::new(), |mut path, component| {
            match component {
                Component::ParentDir => {
                    path.pop();
                }
                Component::CurDir => {}
                other => path.push(other),
            }
            path
        })
}

#[test]
fn test_relative_links_and_anchors_resolve() {
    let mut fixture = pages();
    fixture.extend(project_pages());

    let actual: Vec<String> = fixture
        .iter()
        .flat_map(|page| {
            let markdown = fs::read_to_string(root().join(page)).unwrap();
            links(&markdown)
                .into_iter()
                .filter(|link| {
                    let (file, anchor) = link.split_once('#').unwrap_or((link, ""));
                    let target = match file {
                        "" => page.clone(),
                        file => normalize(&page.parent().unwrap().join(file)),
                    };
                    let target = root().join(target);
                    let found = target.exists()
                        && (anchor.is_empty()
                            || anchors(&fs::read_to_string(target).unwrap()).contains(anchor));
                    !found
                })
                .map(|link| format!("{}: {link}", page.display()))
                .collect::<Vec<_>>()
        })
        .collect();

    let expected: Vec<String> = vec![];
    assert_eq!(actual, expected);
}

#[test]
fn test_every_page_has_one_title() {
    let mut fixture = pages();
    fixture.extend(project_pages());

    let actual: Vec<PathBuf> = fixture
        .into_iter()
        .filter(|page| page.starts_with("docs"))
        .filter(|page| {
            let markdown = fs::read_to_string(root().join(page)).unwrap();
            let titles = prose(&markdown)
                .into_iter()
                .filter(|line| line.starts_with("# "))
                .count();
            !markdown.starts_with("# ") || titles != 1
        })
        .collect();

    let expected: Vec<PathBuf> = vec![];
    assert_eq!(actual, expected);
}

#[test]
fn test_index_links_to_every_page() {
    let fixture = fs::read_to_string(root().join("docs/README.md")).unwrap();

    let linked: HashSet<String> = links(&fixture)
        .into_iter()
        .map(|link| link.split('#').next().unwrap().to_string())
        .collect();
    let actual: Vec<PathBuf> = pages()
        .into_iter()
        .filter(|page| page.starts_with("docs") && !page.ends_with("README.md"))
        .filter(|page| !linked.contains(page.file_name().unwrap().to_str().unwrap()))
        .collect();

    let expected: Vec<PathBuf> = vec![];
    assert_eq!(actual, expected);
}

#[test]
fn test_decision_index_links_to_every_record() {
    let fixture = fs::read_to_string(root().join("docs/decisions/README.md")).unwrap();

    let linked = links(&fixture);
    let actual: Vec<PathBuf> = project_pages()
        .into_iter()
        .filter(|page| page.starts_with("docs") && !page.ends_with("README.md"))
        .filter(|page| !linked.iter().any(|link| page.ends_with(link)))
        .collect();

    let expected: Vec<PathBuf> = vec![];
    assert_eq!(actual, expected);
}

#[test]
fn test_provider_tables_match_the_built_in_providers() {
    let fixture = fs::read_to_string(root().join("docs/providers.md")).unwrap();
    let config =
        fs::read_to_string(root().join("crates/forge_repo/src/provider/provider.json")).unwrap();
    let config: Vec<serde_json::Value> = serde_json::from_str(&config).unwrap();

    let mut actual: Vec<&str> = prose(&fixture)
        .into_iter()
        .skip_while(|line| *line != "## Supported providers")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter(|line| line.starts_with('|'))
        .filter_map(|line| line.split('`').nth(1))
        .collect();
    actual.sort();

    // The generic endpoints are described in their own section.
    let mut expected: Vec<&str> = config
        .iter()
        .map(|provider| provider["id"].as_str().unwrap())
        .filter(|id| !id.ends_with("_compatible"))
        .collect();
    expected.sort();
    assert_eq!(actual, expected);
}
