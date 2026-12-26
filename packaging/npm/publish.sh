#!/bin/sh
# Publishes the packages created by build.mjs.
#
# Usage: publish.sh <directory with the packages>
#
# Versions that are already published are skipped, so it can be run again after
# a failure. @wissetty/cli is the last one, because it needs all the others.

set -eu

[ $# -eq 1 ] && [ -f "$1/cli/package.json" ] || {
    echo "Usage: publish.sh <directory with the packages>" >&2
    exit 1
}

for dir in "$1"/cli-* "$1/cli"; do
    package=$(node -p 'const p = JSON.parse(fs.readFileSync(process.argv[1])); `${p.name}@${p.version}`' "$dir/package.json")
    if [ -n "$(npm view "$package" version 2>/dev/null || true)" ]; then
        echo "$package is already published"
    else
        (cd "$dir" && npm publish)
    fi
done
