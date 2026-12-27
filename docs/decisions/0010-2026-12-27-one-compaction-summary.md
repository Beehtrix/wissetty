# 0010: A conversation has one summary of limited size

- **Date:** 2026-12-27
- **Status:** in force
- **Source:** [#138](https://github.com/aigent-ist/wissetty/issues/138)

## Decision

- A compaction takes over the previous summary and replaces it, instead of adding another one.
- The data of the summary is stored with its message. The next compaction continues from the data, not from the text.
- The summary stays below a quarter of `token_threshold`, or 25,000 tokens without a threshold. The limit is checked on the finished text.
- Above the limit, the least important entries are left out first. Changed files, the task list and the latest texts of the agent stay longest, then the messages of the user.

[Configuration](../configuration.md#compact-shorten-long-conversations) describes the order and the settings.

## Reasons

- Every summary stayed forever, so in very long sessions the summaries alone exceeded the limit and compactions freed less and less.
- In a simulated run of 900 responses with a limit of 100,000 tokens, 119 summaries filled the context to 139,672 tokens. With one summary it stayed at about 67,000 tokens after each compaction, and the distance between compactions settled at about 15 responses, also after 3,000 responses.

## Rejected

- **Dropping the oldest summaries:** loses user messages and changed files without a choice.
- **Keeping the last two summaries:** has no size limit when single summaries are large.
- **Reading the data back from the text:** breaks when the text changes or a message contains similar text.
- **A setting for the limit:** nobody needs it so far.
- **A summary written by a model:** a separate feature, [#162](https://github.com/aigent-ist/wissetty/issues/162).

## Consequences

- In very long sessions, old details are lost. The agent can read the files again.
- Summaries stored by older versions have no data. They stay as they are, next to the new one.
