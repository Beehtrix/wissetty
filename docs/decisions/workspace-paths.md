# The database stores workspace paths

Decided in December 2026.

## Decision

Saving a conversation also saves the path of its directory in the `workspaces` table. This is always on.

## Reasons

- Conversations refer to their directory only by a hash, which cannot be reversed. Without the path, a tool that reads the database cannot tell where a conversation took place.
- The path is not new information in this file: the conversations already contain the working directory.

## Rejected

- **A `path` column in `conversations`:** it repeats the path in every row.
- **A separate number as the primary key:** nothing would use it, because conversations already refer to `workspace_id`.
- **A placeholder for existing conversations:** it would look like a real path.

## Consequences

- An existing conversation has no path until one is saved again in the same directory. Tools must handle a missing entry.
- The path stays when the last conversation of a workspace is deleted.
- A path that is not valid UTF-8 is stored with replacement characters. The ID still identifies the workspace.
