#!/usr/bin/env bash

# Downloads a PowerShell version for the terminal tests in
# crates/forge_main/tests/powershell. Runs on Linux and in Git Bash on Windows.
# Usage: ./powershell-test-tools.sh VERSION DIRECTORY    creates DIRECTORY/pwsh

set -euo pipefail

if [[ $# -ne 2 ]]; then
    echo "Usage: $0 VERSION DIRECTORY" >&2
    exit 2
fi
version="$1"
mkdir -p "$2"
target="$(cd "$2" && pwd)"

case "$(uname -s)" in
    Linux) archive="powershell-$version-linux-x64.tar.gz" ;;
    *) archive="PowerShell-$version-win-x64.zip" ;;
esac
case "$archive" in
    powershell-7.4.22-linux-x64.tar.gz) hash=9de443bef974f219c98a33b0f4096aace7f30b42188f37a1b14c5da7e82c8a6a ;;
    PowerShell-7.4.22-win-x64.zip) hash=5f89f51860a1a3b07937945663afd7cbd44387361ff9985f5758939cb9bd6359 ;;
    powershell-7.7.1-linux-x64.tar.gz) hash=a65a8c81e51dbc4d4f492c737b0a0c635444107748bfb470b04819932dde79eb ;;
    PowerShell-7.7.1-win-x64.zip) hash=8f4c3878c8da9a5a599c23294fd585ab3c4269a4ec140cf18b7904cdca132a48 ;;
    *)
        echo "No checksum for $archive" >&2
        exit 1
        ;;
esac

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl -fsSL --retry 3 -o "$work/$archive" \
    "https://github.com/PowerShell/PowerShell/releases/download/v$version/$archive"
(cd "$work" && echo "$hash  $archive" | sha256sum -c -)
case "$archive" in
    *.zip)
        # Git Bash has no unzip, and only the tar of Windows reads ZIP files
        (cd "$target" && /c/Windows/System32/tar.exe -xf "$(cygpath -w "$work/$archive")")
        ;;
    *)
        tar -xzf "$work/$archive" -C "$target"
        chmod +x "$target/pwsh"
        ;;
esac
"$target/pwsh" --version
