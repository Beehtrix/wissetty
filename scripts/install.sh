#!/bin/sh
# Installs a released wissetty binary after checking its SHA-256 sum.
#
# Usage: install.sh [--version <tag>] [--dir <directory>]
#
#   --version  Release to install, for example v1.0.0 (default: the latest one)
#   --dir      Directory for the binary (default: ~/.local/bin)
#
# Only the binary is written. Shell startup files are never changed.

set -eu

REPO_URL="https://github.com/aigent-ist/wissetty"

fail() {
    printf 'error: %s\n' "$1" >&2
    exit 1
}

usage() {
    printf 'Usage: install.sh [--version <tag>] [--dir <directory>]\n'
}

has() {
    command -v "$1" >/dev/null 2>&1
}

# Prints the name of the release file for this machine
binary_name() {
    os=$(uname -s)
    arch=$(uname -m)

    case "$arch" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) fail "no binary for the $arch architecture, build from source: $REPO_URL" ;;
    esac

    case "$os" in
        Linux)
            if [ "$(uname -o 2>/dev/null || true)" = "Android" ]; then
                [ "$arch" = aarch64 ] || fail "no Android binary for $arch"
                echo "wissetty-aarch64-linux-android"
            else
                # Statically linked, so it does not depend on the system libc
                echo "wissetty-$arch-unknown-linux-musl"
            fi
            ;;
        Darwin)
            # A shell running under Rosetta reports x86_64 on Apple silicon
            if [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
                arch=aarch64
            fi
            echo "wissetty-$arch-apple-darwin"
            ;;
        *) fail "$os is not supported by this script, download a binary from $REPO_URL/releases" ;;
    esac
}

# download <url> <file>
download() {
    if has curl; then
        curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -o "$2" "$1"
    elif has wget; then
        wget -q -O "$2" "$1"
    else
        fail "curl or wget is required"
    fi || fail "could not download $1"
}

# Prints the SHA-256 sum of a file
sha256() {
    if has sha256sum; then
        sha256sum "$1"
    elif has shasum; then
        shasum -a 256 "$1"
    else
        fail "sha256sum or shasum is required to check the download"
    fi | cut -d ' ' -f 1
}

main() {
    version=""
    dir=""
    while [ $# -gt 0 ]; do
        case "$1" in
            --version | --dir)
                [ $# -ge 2 ] && [ -n "$2" ] || fail "$1 needs a value"
                if [ "$1" = --version ]; then version=$2; else dir=$2; fi
                shift 2
                ;;
            -h | --help)
                usage
                exit 0
                ;;
            *)
                usage >&2
                fail "unknown option: $1"
                ;;
        esac
    done
    if [ -z "$dir" ]; then
        [ -n "${HOME:-}" ] || fail "HOME is not set, use --dir"
        dir="$HOME/.local/bin"
    fi

    name=$(binary_name)
    if [ -n "$version" ]; then
        url="$REPO_URL/releases/download/v${version#v}/$name"
    else
        url="$REPO_URL/releases/latest/download/$name"
    fi

    # Next to the target, so that the final move replaces the binary in one step
    mkdir -p "$dir"
    tmp=$(mktemp -d "$dir/.wissetty-install.XXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 1' HUP INT TERM

    printf 'Downloading %s\n' "$url"
    download "$url" "$tmp/$name"
    download "$url.sha256" "$tmp/$name.sha256"

    expected=$(cut -d ' ' -f 1 "$tmp/$name.sha256")
    actual=$(sha256 "$tmp/$name")
    [ -n "$actual" ] && [ "$expected" = "$actual" ] ||
        fail "the SHA-256 sum of $name does not match, nothing was installed"

    chmod 755 "$tmp/$name"
    mv -f "$tmp/$name" "$dir/wissetty"
    printf 'Installed %s\n' "$dir/wissetty"

    case ":${PATH:-}:" in
        *":$dir:"*) ;;
        *) printf 'Add %s to your PATH to run wissetty\n' "$dir" ;;
    esac
}

# Called on the last line, so a partly downloaded script does nothing
main "$@"
