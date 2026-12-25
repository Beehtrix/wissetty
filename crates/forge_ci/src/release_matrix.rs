use serde::Serialize;
use serde_json::Value;

/// Matrix entry for build targets
#[derive(Serialize, Clone)]
pub struct MatrixEntry {
    pub os: &'static str,
    pub target: &'static str,
    pub binary_name: &'static str,
    pub binary_path: &'static str,
    pub cross: &'static str,
    /// How the runner can start the built binary
    pub launch: Launch,
}

/// Ways to start a built binary on the runner that built it
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Launch {
    /// The runner starts the binary itself
    Direct,
    /// The runner needs QEMU to start the binary
    Qemu,
    /// The runner cannot start the binary
    Skip,
}

#[derive(Clone)]
pub struct ReleaseMatrix(Vec<MatrixEntry>);

impl Default for ReleaseMatrix {
    /// Returns a vector of all build matrix entries
    fn default() -> Self {
        // GitHub's Apple Silicon runners start Intel binaries through Rosetta
        ReleaseMatrix(vec![
            MatrixEntry {
                os: "ubuntu-latest",
                target: "x86_64-unknown-linux-musl",
                binary_name: "wissetty-x86_64-unknown-linux-musl",
                binary_path: "target/x86_64-unknown-linux-musl/release/wissetty",
                cross: "true",
                launch: Launch::Direct,
            },
            MatrixEntry {
                os: "ubuntu-latest",
                target: "aarch64-unknown-linux-musl",
                binary_name: "wissetty-aarch64-unknown-linux-musl",
                binary_path: "target/aarch64-unknown-linux-musl/release/wissetty",
                cross: "true",
                launch: Launch::Qemu,
            },
            MatrixEntry {
                os: "ubuntu-latest",
                target: "x86_64-unknown-linux-gnu",
                binary_name: "wissetty-x86_64-unknown-linux-gnu",
                binary_path: "target/x86_64-unknown-linux-gnu/release/wissetty",
                cross: "false",
                launch: Launch::Direct,
            },
            MatrixEntry {
                os: "ubuntu-latest",
                target: "aarch64-unknown-linux-gnu",
                binary_name: "wissetty-aarch64-unknown-linux-gnu",
                binary_path: "target/aarch64-unknown-linux-gnu/release/wissetty",
                cross: "true",
                launch: Launch::Qemu,
            },
            MatrixEntry {
                os: "macos-latest",
                target: "x86_64-apple-darwin",
                binary_name: "wissetty-x86_64-apple-darwin",
                binary_path: "target/x86_64-apple-darwin/release/wissetty",
                cross: "false",
                launch: Launch::Direct,
            },
            MatrixEntry {
                os: "macos-latest",
                target: "aarch64-apple-darwin",
                binary_name: "wissetty-aarch64-apple-darwin",
                binary_path: "target/aarch64-apple-darwin/release/wissetty",
                cross: "false",
                launch: Launch::Direct,
            },
            MatrixEntry {
                os: "windows-latest",
                target: "x86_64-pc-windows-msvc",
                binary_name: "wissetty-x86_64-pc-windows-msvc.exe",
                binary_path: "target/x86_64-pc-windows-msvc/release/wissetty.exe",
                cross: "false",
                launch: Launch::Direct,
            },
            MatrixEntry {
                os: "windows-latest",
                target: "aarch64-pc-windows-msvc",
                binary_name: "wissetty-aarch64-pc-windows-msvc.exe",
                binary_path: "target/aarch64-pc-windows-msvc/release/wissetty.exe",
                cross: "false",
                launch: Launch::Skip,
            },
            MatrixEntry {
                os: "ubuntu-latest",
                target: "aarch64-linux-android",
                binary_name: "wissetty-aarch64-linux-android",
                binary_path: "target/aarch64-linux-android/release/wissetty",
                cross: "true",
                launch: Launch::Skip,
            },
        ])
    }
}

impl ReleaseMatrix {
    pub fn entries(&self) -> Vec<MatrixEntry> {
        self.0.clone()
    }
}

impl From<ReleaseMatrix> for Value {
    fn from(value: ReleaseMatrix) -> Self {
        serde_json::json!({
            "include": value.entries()
        })
    }
}
