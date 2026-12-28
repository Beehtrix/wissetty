#!/usr/bin/env bash
# Checks the title in PR_TITLE and the description in PR_BODY of a pull request.
# The Title workflow contains a copy of this script, so a pull request that
# passes here passes there too. After a change, run the tests of forge_ci, which
# write the workflow again.
set -euo pipefail

failed=0
fail() {
  echo "::error::$1"
  failed=1
}

# The types are those of the categories in .github/release-drafter.yml. Only
# dependency updates have a scope.
pattern='^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test)(\(deps(-dev)?\))?!?: [^ ]'
if ! [[ "${PR_TITLE:-}" =~ $pattern ]]; then
  fail "write the title as 'type: description' without a scope, see 'Pull requests' in CONTRIBUTING.md"
fi

# Dependabot writes its own descriptions.
if [[ "${PR_AUTHOR:-}" != "dependabot[bot]" ]]; then
  # Prints one line for each problem. Comments and code blocks are not headings
  # and a section with only a comment is empty.
  problems=$(printf '%s\n' "${PR_BODY:-}" | tr -d '\r' | awk '
    function close_section() {
      if (name != "" && !filled) print "the section \"" name "\" is empty, fill it in or remove it if it is optional"
    }
    BEGIN {
      count = split("Problem|Change|Verification|Known limits|Merge notes|Release note", order, "|")
      for (i = 1; i <= count; i++) rank[order[i]] = i
    }
    {
      line = $0
      if (!fence) {
        text = ""
        while (line != "") {
          if (comment) {
            end = index(line, "-->")
            if (!end) break
            line = substr(line, end + 3)
            comment = 0
          } else {
            start = index(line, "<!--")
            if (!start) { text = text line; break }
            text = text substr(line, 1, start - 1)
            line = substr(line, start + 4)
            comment = 1
          }
        }
        line = text
      }
      if (line ~ /^ ? ? ?(```|~~~)/) { fence = !fence; filled = 1; next }
      if (!fence && line ~ /^## /) {
        close_section()
        name = substr(line, 4)
        sub(/[ \t]+$/, "", name)
        filled = 0
        if (!(name in rank)) print "the section \"" name "\" is not in the template, use a heading with ### inside a section of the template"
        else if (name in seen) print "the section \"" name "\" is there twice"
        else if (rank[name] < last) print "the section \"" name "\" is not in the order of the template"
        else last = rank[name]
        seen[name] = 1
        next
      }
      if (!fence && line ~ /Generated with \[/) print "remove the line \"Generated with\""
      if (line ~ /[^ \t]/) {
        if (name == "" && !early) { print "text before the first section, move it into a section"; early = 1 }
        if (line !~ /^#+ /) filled = 1
      }
    }
    END {
      close_section()
      for (i = 1; i <= 3; i++) if (!(order[i] in seen)) print "the section \"## " order[i] "\" is missing"
    }')
  if [[ -n "$problems" ]]; then
    while IFS= read -r problem; do
      fail "description: $problem"
    done <<< "$problems"
    echo "The sections are described in .github/PULL_REQUEST_TEMPLATE.md. Edit the description, and the check runs again."
  fi
fi

exit "$failed"
