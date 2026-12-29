#!/usr/bin/env bash

# Builds the worktree that contains this script and starts the result for a
# trial by hand, without the real data and startup files of the user.
# docs/development.md describes the use.

set -euo pipefail

usage() {
    cat <<'USAGE'
Usage: scripts/dev.sh [zsh|bash|pwsh] [--no-build] [--reset | --data DIR]

Without a shell, starts the interactive mode in the current directory.

  zsh|bash|pwsh  start a clean shell with the plugin of this build
  --no-build     use the last successful build of this worktree
  --reset        delete the trial data first, except the login
  --data DIR     use another data directory than ~/.wissetty-dev
USAGE
}

fail() {
    echo "dev.sh: $1" >&2
    exit 1
}

shell="" build=true reset=false data=""
while (($#)); do
    case "$1" in
        zsh | bash | pwsh) shell="$1" ;;
        --no-build) build=false ;;
        --reset) reset=true ;;
        --data)
            [[ -n "${2-}" ]] || fail "--data needs a directory"
            data="$2"
            shift
            ;;
        -h | --help)
            usage
            exit
            ;;
        *)
            usage >&2
            exit 2
            ;;
    esac
    shift
done
# Only the own directory of the trials is ever emptied
! $reset || [[ -z "$data" ]] || fail "--reset cannot be used with --data"
data="${data:-$HOME/.wissetty-dev}"
[[ -z "$shell" ]] || command -v "$shell" >/dev/null || fail "$shell is not installed"

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if $build; then
    features=()
    [[ "$shell" != pwsh ]] || features=(--features forge_main/powershell)
    # Cargo reads the toolchain and its settings from the current directory
    (cd "$root" && cargo build --target-dir "$root/target" ${features[@]+"${features[@]}"})
fi
binary="$root/target/debug/wissetty"
[[ -x "$binary" ]] || fail "there is no build in $root/target yet, run it without --no-build"

mkdir -p "$data"
data="$(cd "$data" && pwd)"
! $reset || find "$data" -mindepth 1 -maxdepth 1 ! -name .credentials.json -exec rm -rf {} +

# The trial runs a copy, because the plugins start the program for every `:`
# command and a build in the meantime would change it
trial="$(mktemp -d)"
# A closed terminal can send the signal twice, the second one must not stop the
# removal
trap 'trap "" HUP TERM; rm -rf "$trial"' EXIT
trap 'exit 129' HUP
trap 'exit 143' TERM
mkdir "$trial/bin"
cp "$binary" "$trial/bin/wissetty"

# Several of these variables name files of the real installation
while read -r name; do
    unset "$name"
done < <(compgen -e | grep -E '^_?(WISSETTY|FORGE)_' || true)
export WISSETTY_CONFIG="$data" WISSETTY_BIN="$trial/bin/wissetty" DEV_TRIAL="$trial"
export PATH="$trial/bin:$PATH"

echo "Version: $("$WISSETTY_BIN" --version)"
echo "Data directory: $data"
case "$shell" in
    "")
        "$WISSETTY_BIN"
        ;;
    zsh)
        cat >"$trial/.zshrc" <<'RC'
path=("$DEV_TRIAL/bin" $path)
HISTFILE="$DEV_TRIAL/history" HISTSIZE=1000 SAVEHIST=1000
autoload -Uz compinit && compinit -d "$DEV_TRIAL/zcompdump"
eval "$("$WISSETTY_BIN" zsh plugin)"
eval "$("$WISSETTY_BIN" zsh theme)"
RC
        ZDOTDIR="$trial" zsh -i
        ;;
    bash)
        cat >"$trial/bashrc" <<'RC'
PATH="$DEV_TRIAL/bin:$PATH"
HISTFILE="$DEV_TRIAL/history"
eval "$("$WISSETTY_BIN" bash plugin)"
eval "$("$WISSETTY_BIN" bash theme)"
RC
        bash --rcfile "$trial/bashrc" -i
        ;;
    pwsh)
        "$WISSETTY_BIN" powershell --help >/dev/null 2>&1 ||
            fail "the last build has no PowerShell support, run it without --no-build"
        cat >"$trial/start.ps1" <<'RC'
Set-PSReadLineOption -HistorySavePath "$env:DEV_TRIAL/history"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
& $env:WISSETTY_BIN powershell plugin | Out-String | Invoke-Expression
& $env:WISSETTY_BIN powershell theme | Out-String | Invoke-Expression
RC
        pwsh -NoLogo -NoProfile -NoExit -File "$trial/start.ps1"
        ;;
esac
