-- Paths of the workspaces, which conversations refer to only by a hash
CREATE TABLE workspaces (
    workspace_id BIGINT PRIMARY KEY NOT NULL,
    path TEXT NOT NULL,
    created_at TIMESTAMP NOT NULL,
    last_accessed_at TIMESTAMP NOT NULL
);
