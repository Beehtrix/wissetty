# The agent does not ask by default

Decided in December 2026 for v1.0.0.

## Decision

Restricted mode stays off by default, and the default `permissions.yaml` allows everything. The agent reads, changes files and runs commands without asking, as in ForgeCode.

## Reasons

- People who move from ForgeCode keep the behaviour they know.
- The agent is meant to finish a task on its own. Many questions in a row teach people to accept without reading.

## Rejected

- **Asking by default from v1.0.0:** it would change how every existing setup works.

## Consequences

The documentation must say clearly that the agent does not ask, before the first use. [Security and privacy](../security-and-privacy.md) describes the risk and how to turn restricted mode on.
