#!/usr/bin/env bash
# Checks the file name and the structure of plan files.
#
# Usage: bash validate-plan.sh PLAN...
#
# Every file is checked before the script ends. Exit codes: 0 when all plans are
# valid, 1 when at least one is not, 2 for wrong usage or a missing tool.
#
# Works with Bash 3.2 and any POSIX awk. Uses no other tool.

set -u
export LC_ALL=C

if [ "$#" -eq 0 ]; then
    echo "Usage: bash validate-plan.sh PLAN..." >&2
    exit 2
fi

if ! command -v awk >/dev/null 2>&1; then
    echo "awk was not found, so the plans were not checked" >&2
    exit 2
fi

# The same rule as in the plan tool of Wissetty
name_rule='^[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]-[A-Za-z0-9][A-Za-z0-9_-]*-v[0-9]+\.md$'

read -r -d '' check_content <<'AWK'
function fail(message) {
    print plan ": " message
    failed = 1
}

function trim(text) {
    sub(/^[ \t]+/, "", text)
    sub(/[ \t]+$/, "", text)
    return text
}

# Text of a line without the heading, list, task and emphasis markers
function bare(text) {
    text = trim(text)
    sub(/^#+[ \t]+/, "", text)
    sub(/^([-*+]|[0-9]+[.)])[ \t]+/, "", text)
    sub(/^\[[ ~x!]\][ \t]+/, "", text)
    sub(/^(Task )?[0-9]+[.:)][ \t]+/, "", text)
    gsub(/^[*_]+|[*_]+$/, "", text)
    return trim(text)
}

BEGIN {
    plan = ENVIRON["PLAN"]
    count = split("Objective|Status|Implementation Plan|Verification Criteria|Potential Risks and Mitigations", required, "|")
}

{ sub(/\r$/, "") }

/^[ \t]*(```|~~~)/ {
    if (!fenced) fail("line " NR ": describe the change in words, code blocks are not allowed")
    fenced = !fenced
    next
}

fenced { next }

/^[ \t]*$/ { next }

{
    if (bare($0) ~ /^\[[^]]*\]$/) fail("line " NR ": replace the placeholder with text: " trim($0))
}

/^#[ \t]/ { titles++; next }

/^##[ \t]/ {
    section = $0
    sub(/^##/, "", section)
    section = trim(section)
    seen[section] = 1
    next
}

/^#/ { next }

{ filled[section] = 1 }

section == "Implementation Plan" && /^([-*+]|[0-9]+[.)])([ \t]|$)/ {
    if ($0 ~ /^- \[[ ~x!]\]([ \t]|$)/) tasks++
    else fail("line " NR ": start the task with \"- [ ]\", \"- [~]\", \"- [x]\" or \"- [!]\"")
}

END {
    if (titles != 1) fail("expected exactly one title (\"# Title\"), found " (titles + 0))
    for (i = 1; i <= count; i++) {
        name = required[i]
        if (!(name in seen)) fail("the section \"## " name "\" is missing")
        else if (!(name in filled)) fail("the section \"## " name "\" is empty")
    }
    if (!tasks) fail("the section \"## Implementation Plan\" has no task")
    exit failed
}
AWK

result=0
for plan in "$@"; do
    valid=1

    name=${plan##*/}
    if ! [[ $name =~ $name_rule ]]; then
        echo "$plan: the file name must be YYYY-MM-DD-name-vN.md"
        valid=0
    fi

    if [ ! -f "$plan" ] || [ ! -r "$plan" ]; then
        echo "$plan: the file does not exist or cannot be read"
        valid=0
    else
        PLAN=$plan awk "$check_content" <"$plan"
        case $? in
        0) ;;
        1) valid=0 ;;
        *)
            echo "$plan: awk failed, so the plan was not checked" >&2
            exit 2
            ;;
        esac
    fi

    if [ "$valid" -eq 1 ]; then
        echo "$plan: valid"
    else
        result=1
    fi
done

exit "$result"
