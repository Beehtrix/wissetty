use std::path::Path;

use anyhow::{Context, Result};
use tokio::fs::File;
use tokio::io::AsyncReadExt;

/// Number of bytes at the start of a file that decide about its type
const SAMPLE_BYTES: u64 = 8192;

/// Detected encoding types based on BOM analysis
#[derive(Debug, Clone, PartialEq, Eq)]
enum Encoding {
    Utf8WithBom,
    Utf16BE,
    Utf16LE,
}

impl Encoding {
    /// Detects BOM (Byte Order Mark) patterns
    fn detect(buffer: &[u8]) -> Option<Self> {
        match (buffer.first(), buffer.get(1), buffer.get(2)) {
            (Some(&0xEF), Some(&0xBB), Some(&0xBF)) => Some(Encoding::Utf8WithBom),
            (Some(&0xFE), Some(&0xFF), _) => Some(Encoding::Utf16BE),
            (Some(&0xFF), Some(&0xFE), _) => Some(Encoding::Utf16LE),
            _ => None,
        }
    }
}

/// Extensions of files that are always text, whatever bytes they contain.
/// Formats that can also be shown as an image, such as SVG, are left out on
/// purpose.
const TEXT_EXTENSIONS: &[&str] = &[
    "bash", "c", "cc", "cjs", "conf", "cpp", "cs", "css", "csv", "cts", "cxx", "dart", "ex", "exs",
    "fish", "go", "gradle", "graphql", "h", "hpp", "hs", "htm", "html", "ini", "ipynb", "java",
    "js", "json", "jsonc", "jsonl", "jsx", "kt", "kts", "less", "lua", "md", "mdx", "mjs", "mts",
    "php", "pl", "proto", "ps1", "py", "pyi", "r", "rb", "rs", "rst", "sass", "scala", "scss",
    "sh", "sql", "svelte", "swift", "tf", "toml", "ts", "tsx", "txt", "vue", "xml", "yaml", "yml",
    "zig", "zsh",
];

/// Returns whether the extension of a path is known to belong to a text file.
/// Upper and lower case are the same.
///
/// # Arguments
/// * `path` - The path to check; the file is not read
pub fn has_text_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| TEXT_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

impl crate::ForgeFS {
    /// Returns the type of a binary file, or nothing if the file is text. The
    /// first match decides: a known text extension, the signature of a known
    /// format, a zero byte.
    ///
    /// # Arguments
    /// * `path` - Path to the file to check
    ///
    /// # Errors
    /// Returns an error if the file cannot be read.
    pub async fn binary_type<T: AsRef<Path>>(path: T) -> Result<Option<String>> {
        let path = path.as_ref();
        if has_text_extension(path) {
            return Ok(None);
        }

        let mut sample = Vec::new();
        File::open(path)
            .await
            .with_context(|| format!("Failed to open file {}", path.display()))?
            .take(SAMPLE_BYTES)
            .read_to_end(&mut sample)
            .await
            .with_context(|| format!("Failed to read file {}", path.display()))?;

        Ok(match infer::get(&sample) {
            Some(info) if info.matcher_type() == infer::MatcherType::Text => None,
            Some(info) => Some(info.mime_type().to_string()),
            None => has_zero_byte(&sample).then(|| "application/octet-stream".to_string()),
        })
    }
}

/// Looks for a zero byte in the first 512 bytes that is not part of UTF-16
/// text
fn has_zero_byte(buffer: &[u8]) -> bool {
    // Always first check for BOM to find out about encoding
    let encoding = Encoding::detect(buffer);

    // Detect 0 bytes to see if file is binary or UTF-16 LE/BE
    // unless we already know that this file has a UTF-16 encoding
    let mut seems_binary = false;
    if encoding != Some(Encoding::Utf16BE)
        && encoding != Some(Encoding::Utf16LE)
        && !buffer.is_empty()
    {
        let mut could_be_utf16le = true; // e.g. 0xAA 0x00
        let mut could_be_utf16be = true; // e.g. 0x00 0xAA
        let mut contains_zero_byte = false;

        // This is a simplified guess to detect UTF-16 BE or LE by just checking
        // if the first 512 bytes have the 0-byte at a specific
        // location. For UTF-16 LE this would be the odd byte index and
        // for UTF-16 BE the even one. Note: this can produce false
        // positives (a binary file that uses a 2-byte encoding of the
        // same format as UTF-16) and false negatives (a UTF-16 file
        // that is using 4 bytes to encode a character).
        const ZERO_BYTE_DETECTION_BUFFER_MAX_LEN: usize = 512;
        for (i, &byte) in buffer
            .iter()
            .enumerate()
            .take(ZERO_BYTE_DETECTION_BUFFER_MAX_LEN)
        {
            let is_endian = i % 2 == 1; // assume 2-byte sequences typical for UTF-16
            let is_zero_byte = byte == 0;

            if is_zero_byte {
                contains_zero_byte = true;
            }

            // UTF-16 LE: expect e.g. 0xAA 0x00
            if could_be_utf16le && (is_endian && !is_zero_byte || !is_endian && is_zero_byte) {
                could_be_utf16le = false;
            }

            // UTF-16 BE: expect e.g. 0x00 0xAA
            if could_be_utf16be && (is_endian && is_zero_byte || !is_endian && !is_zero_byte) {
                could_be_utf16be = false;
            }

            // Return if this is neither UTF16-LE nor UTF16-BE and thus treat as
            // binary
            if is_zero_byte && !could_be_utf16le && !could_be_utf16be {
                break;
            }
        }

        // Handle case of 0-byte included
        if contains_zero_byte && !could_be_utf16le && !could_be_utf16be {
            seems_binary = true;
        }
    }

    seems_binary
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use tempfile::TempDir;

    use crate::ForgeFS;

    async fn binary_type(name: &str, content: &[u8]) -> Option<String> {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join(name);
        tokio::fs::write(&path, content).await.unwrap();
        ForgeFS::binary_type(path).await.unwrap()
    }

    #[tokio::test]
    async fn test_binary_type_of_text() {
        let mut late_zero_byte = vec![b'H'; 600];
        late_zero_byte[599] = 0;
        let fixture: [(&str, &[u8]); 7] = [
            ("empty", b""),
            ("plain", b"Hello, world!"),
            ("page", b"<!DOCTYPE html><html></html>"),
            ("script", b"#!/bin/sh\necho"),
            ("utf8-bom", b"\xEF\xBB\xBFHello"),
            ("utf16", b"H\0e\0l\0l\0o\0"),
            ("late", &late_zero_byte),
        ];

        let mut actual = Vec::new();
        for (name, content) in fixture {
            actual.push((name, binary_type(name, content).await));
        }

        let expected = fixture.map(|(name, _)| (name, None)).to_vec();
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_binary_type_of_known_signatures() {
        // The PDF has no zero byte
        let actual = (
            binary_type("report.pdf", b"%PDF-1.4\n1 0 obj\n").await,
            binary_type("report", b"%PDF-1.4\n1 0 obj\n").await,
            binary_type("image.png", b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").await,
            binary_type("old.doc", b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1").await,
        );

        let expected = (
            Some("application/pdf".to_string()),
            Some("application/pdf".to_string()),
            Some("image/png".to_string()),
            Some("application/x-ole-storage".to_string()),
        );
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_binary_type_of_unknown_format_with_zero_byte() {
        let actual = binary_type("data.bin", b"Hello\0World").await;
        let expected = Some("application/octet-stream".to_string());
        assert_eq!(actual, expected);
    }

    #[tokio::test]
    async fn test_binary_type_prefers_known_text_extension() {
        let actual = (
            binary_type("kind.ts", b"const magic = '%PDF-1.4'").await,
            binary_type("KIND.TS", b"const magic = '%PDF-1.4'").await,
            binary_type("zero.json", b"\"a\0b\"").await,
        );
        let expected = (None, None, None);
        assert_eq!(actual, expected);
    }
}
