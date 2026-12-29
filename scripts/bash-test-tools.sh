#!/usr/bin/env bash

# Builds a Bash version or a ble.sh version for the terminal tests in
# crates/forge_main/tests/bash.
# Usage: ./bash-test-tools.sh bash VERSION DIRECTORY    creates DIRECTORY/bash
#        ./bash-test-tools.sh blesh COMMIT DIRECTORY    creates DIRECTORY/ble.sh

set -euo pipefail

if [[ $# -ne 3 ]]; then
    echo "Usage: $0 bash VERSION DIRECTORY | blesh COMMIT DIRECTORY" >&2
    exit 2
fi
tool="$1" version="$2"
mkdir -p "$3"
target="$(cd "$3" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"

case "$tool" in
    bash)
        case "$version" in
            3.2.57) hash=3fa9daf85ebf35068f090ce51283ddeeb3c75eb5bc70b1a4a7cb05868bfe06a4 ;;
            4.4.18) hash=604d9eec5e4ed5fd2180ee44dd756ddca92e0b6aa4217bbab2b6227380317f23 ;;
            5.0) hash=b4a80f2ac66170b2913efbfb9f2594f1f76c7b1afd11f799e22035d63077fb4d ;;
            5.3) hash=0d5cd86965f869a26cf64f4b71be7b96f90a3ba8b3d74e27e8e9d9d5550f31ba ;;
            *)
                echo "No checksum for Bash $version" >&2
                exit 1
                ;;
        esac
        download() {
            # Without --retry-all-errors, curl does not retry a reset connection
            curl -fsSL --connect-timeout 20 --retry 3 --retry-all-errors \
                -o bash.tar.gz "$1/bash/bash-$version.tar.gz"
        }
        # ftpmirror.gnu.org redirects to a mirror nearby. The checksum covers both.
        download https://ftpmirror.gnu.org/gnu || download https://ftp.gnu.org/gnu
        echo "$hash  bash.tar.gz" | sha256sum -c -
        tar -xzf bash.tar.gz
        cd "bash-$version"
        # The older versions do not compile as current C. The build tools of Bash
        # ignore CFLAGS, so the compiler gets the standard too.
        export CC="gcc -std=gnu89" CFLAGS="-O1 -std=gnu89 -w"
        # In 3.2 two parallel makes build lib/readline and delete each other's files
        jobs=2
        [[ "$version" != 3.2.* ]] || jobs=1
        if ! { ./configure --without-bash-malloc && make -j"$jobs"; } >build.log 2>&1; then
            tail -n 40 build.log >&2
            exit 1
        fi
        cp bash "$target/bash"
        "$target/bash" --version
        ;;
    blesh)
        git init -q ble.sh
        cd ble.sh
        # The submodule has a relative address
        git remote add origin https://github.com/akinomyoga/ble.sh.git
        git fetch -q --depth 1 origin "$version"
        git checkout -q FETCH_HEAD
        git submodule update -q --init --recursive --depth 1
        make >build.log 2>&1 || {
            tail -n 40 build.log >&2
            exit 1
        }
        cp -R out/. "$target/"
        ;;
    *)
        echo "Unknown tool: $tool" >&2
        exit 2
        ;;
esac
