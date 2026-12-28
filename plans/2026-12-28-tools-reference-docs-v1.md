# Tools reference documentation

## Objective

Users of Wissetty cannot find in `docs/` what the built-in tools are, which parameters and limits they have, and which permission rule each one falls under. The model-facing tool descriptions in `crates/forge_domain/src/tools/descriptions/` are detailed, but the user-facing documentation mentions tools only in passing and contains factual errors. This plan adds a tools reference page and fixes the outdated statements, closing issue #275.

## Out of Scope

- Any change to tool behavior, tool names or tool parameters.
- A test that compares `docs/tools.md` against `ToolCatalog` (a code change beyond docs; the existing description snapshots already catch renames).
- Release notes: `docs/releases/` has only `v1.0.0.md` and no draft file, so there is nothing to append to.

## Status

- Done: all tasks
- Next: merge the pull request
- Open questions: none

## Implementation Plan

- [x] 1. Fix the tool-name list in `docs/customization.md:90`
    - Replace `search` with `fs_search` and say that `search` is accepted as an old name (alias in `crates/forge_app/src/tool_resolver.rs:13-22`).
    - Add `followup`, which `ToolCatalog` defines in `crates/forge_domain/src/tools/catalog.rs:53`.
    - Link to the new `docs/tools.md` (task 4) for what each tool does.
    - The example front matter above the table (line 62) uses `search`; keep it consistent with the canonical name.

- [x] 2. Update the model-facing `read` description and the service doc comment
    - `crates/forge_domain/src/tools/descriptions/fs_read.md:4-8` still tells the model to pass `start_line`/`end_line`; describe the real schema (`range {start_line, end_line}`, `show_line_numbers` from `crates/forge_domain/src/tools/catalog.rs:203-219`).
    - `crates/forge_services/src/tool_services/fs_read.rs:97-105` says binary files are rejected; the tool returns images and PDFs as visual content (`fs_read.rs:147-168`). Rewrite the comment to match.
    - Accept the affected insta snapshots with `cargo insta test --accept` (tests in `crates/forge_app/src/tool_registry.rs:958-1040` render the description).

- [x] 3. Create `docs/tools.md`
    - One page, `# Tools` title, in the style of the other docs pages (English, relative links, one topic per page).
    - Intro: what the tools are; names are the exact strings used in the `tools:` field of an agent (`customization.md`) and in `permissions.yaml` rules (`security-and-privacy.md`); how to see them (`/tools` in `usage.md`, `wissetty list tool <agent>` in `cli.md`).
    - Summary table: tool name, one-line description, permission rule it is checked against, taken from `crates/forge_domain/src/tools/catalog.rs:721-817` (`read`+`fs_search` -> `read`; `write`+`patch`+`multi_patch`+`remove` -> `write`; `shell` -> `command`; `fetch` -> `url`; the rest are not asked about).
    - Per-tool sections grouped as files, shell, web, tasks and plans: parameters, defaults from `crates/forge_config/.wissetty.toml` (`max_read_lines = 2000`, `max_line_chars = 2000`, `max_image_size_bytes = 262144`, `tool_timeout_secs = 300`, `max_stdout_prefix_lines`/`max_stdout_suffix_lines` = 100) with a link to `configuration.md`, one example prompt, and what happens on error.
    - `read` section covers images, PDFs and the model-modality check of `crates/forge_app/src/tool_registry.rs:194-198`.
    - Section for tools that join the list dynamically: MCP tools (`mcp_<server>_tool_<tool>`, the `mcp__server__tool` spelling is also accepted, `crates/forge_app/src/tool_resolver.rs:349-376`) and calling another agent by its ID.
    - Section for deprecated aliases: `search`, `forge`, capitalized `Read`/`Write`/`Task` (`crates/forge_app/src/tool_resolver.rs:13-22`).

- [x] 4. Link `docs/tools.md` from the other pages
    - `docs/README.md`: an entry under "Everyday workflows".
    - `docs/mcp.md:3`: link "built-in tools" to `tools.md`.
    - `docs/usage.md:69` (`/tools` row) and `docs/cli.md:106` (`list tool` row): link to `tools.md`.
    - `docs/security-and-privacy.md` permission-rule table: note which tools each rule covers with a link to `tools.md`, without duplicating the table.

- [x] 5. Verify and open the pull request
    - DONE: snapshots accepted with `cargo insta test --accept`; the four snapshot diffs contain only the changed `range`/`show_line_numbers` sentence
    - DONE: the slow `test_compactions_are_spaced_for_every_limit` passes in isolation (30.7 s, below its timeout); unrelated to this change
    - DONE: the quality-check script passes (fmt, clippy, clippy-strings, test, licenses)
    - DONE: the two additional snapshots in `forge_domain` (`tool_usage`) and `forge_repo` (`openai_responses_all_catalog_tools`) that render the `read` description were diffed and accepted
    - Run the repository checks with the quality-check script (tests, lint).
    - Confirm the names in `docs/tools.md` equal the variants of `ToolCatalog` in `crates/forge_domain/src/tools/catalog.rs:41-60`.
    - Commit on `docs/tools-reference`, push and open a PR that closes #275.

## Verification Criteria

- The quality-check script reports no failures after the change (test and lint).
- The accepted snapshot of the rendered `read` description contains `range` and `show_line_numbers` and no longer contains the bare "start_line and end_line" parameter sentence.
- Every name in the `docs/tools.md` summary table matches a `ToolCatalog` variant name from `catalog.rs:41-60`, and the permission column matches `to_policy_operation` in `catalog.rs:721-817`.
- `docs/customization.md` no longer lists `search` as the canonical name and lists `followup`.

## Decisions

- The tools reference goes to a new page `docs/tools.md` rather than extending `usage.md`, following the project rule of one topic per page.
- Claude Code and OpenCode are the format models: a summary table plus grouped per-tool sections with parameters, limits and the permission mapping. Codex has no per-tool reference and was not followed.
- The page documents tools as shipped, including the deprecated aliases, instead of removing them, because user agent files and MCP-derived prompts may still use them.

## Potential Risks and Mitigations

1. **Snapshot churn from the `read` description change**
   Mitigation: review the diff of each accepted snapshot; the change is text-only, the schema stays untouched.
2. **The docs drift from `ToolCatalog` again**
   Mitigation: known limit, out of scope; the existing `all_rendered_tool_descriptions` snapshot already fails on renames.
