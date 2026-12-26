# Store the paths of workspaces

## Objective

A conversation stores only the hash of its working directory. The hash cannot be reversed, so no tool that reads the database can tell where a conversation took place. Store the path of each workspace next to its ID.

## Out of Scope

- Commands to list, name or switch workspaces: a separate topic.

## Status

- Done: tasks 1–3
- Next: review; before merge move the decisions to `docs/decisions/` and remove this plan
- Open questions: none

## Implementation Plan

- [x] 1. Add a migration that creates `workspaces` (`workspace_id` as primary key, `path`, `created_at`, `last_accessed_at`), and the table in `database/schema.rs`.
- [x] 2. Pass the working directory to `ConversationRepositoryImpl`. `upsert_conversation` writes the workspace in the same transaction as the conversation. A repeated write changes only `last_accessed_at`.
- [x] 3. Describe the stored path in `docs/security-and-privacy.md`.

## Verification Criteria

- Tests: first write, repeated write, second workspace, migration of a database that has conversations.
- `cargo insta test`, `cargo clippy` with `-D warnings`, `cargo fmt --check`.

## Decisions

- `workspace_id` is the primary key. A separate number would need its own source of unique values and nothing would use it.
- Existing conversations get no row until one is saved again in that directory. Their paths are unknown, and a placeholder would look like a real path.
- Recording is always on. The conversations in the same file already contain the working directory.
- Rejected: a `path` column in `conversations`: it repeats the path in every row.

## Potential Risks and Mitigations

1. **A path that is not valid UTF-8 is stored with replacement characters**
   Mitigation: none, a known limit. The ID still identifies the workspace.
2. **The row stays when the last conversation of a workspace is deleted**
   Mitigation: the documentation says so.
