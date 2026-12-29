# Fork the current conversation for a subagent, behind an experimental switch

## Objective

With the new setting `fork_subagent`, the main agent can start a subagent that knows the conversation so far: `task` gets the parameter `context` with the values `fresh` and `fork`. Work that depends on earlier findings no longer has to be retold. It is experimental and off by default. Without it nothing changes, except that `task` no longer mentions agents that do not exist. Source: issue #293.

## Out of Scope

- Background tasks, separate worktrees, partial history and another model for a fork, as in the issue.
- A fork of a subagent. Only the main conversation can be forked.

## Status

- Done: a prototype on this branch, not committed. It covers tasks 2 to 4 without the setting.
- Next: task 1
- Open questions: none

## Implementation Plan

- [ ] 1. Add the setting `fork_subagent`, `false` by default, next to `research_subagent` (`crates/forge_config/src/config.rs:308`, `crates/forge_config/.wissetty.toml:27`, `wissetty.schema.json:252`). Every key can already be set by a variable (`crates/forge_config/src/reader.rs:199`), here `WISSETTY_FORK_SUBAGENT=true`.
  - Test in `reader.rs`: off by default, on with the variable.
- [ ] 2. Add `context` to `TaskInput` (`crates/forge_domain/src/tools/catalog.rs:79`), `fresh` when it is missing. Give `ToolCallContext` an optional copy of the context of the last request (`crates/forge_domain/src/tools/call/context.rs`). The orchestrator fills it after the request hooks (`crates/forge_app/src/orch.rs`), so it includes the effect of a compaction. It does this only for the main conversation and only when the setting is on, so nobody else pays for the copy.
- [ ] 3. Show the choice to the model only when the setting is on. Depends on 1 and 2.
  - Pass the setting to the description through `TemplateConfig` (`crates/forge_domain/src/system_context.rs:66`), filled in `build_template_config` (`crates/forge_app/src/app.rs:36`). Use this function in `crates/forge_app/src/tool_registry.rs:401` too, instead of the same mapping there. The section about `context` in `descriptions/task.md` is conditional and says that only fresh agents can be resumed.
  - When the setting is off, `get_system_tools` in `tool_registry.rs` removes `context` from the schema of `task`.
  - Remove the line about agents with "access to current context" in both cases, because no such agent exists.
  - Tests: with the setting off, description and schema of `task` have no `context`; with it on, both have it. Snapshots that use the raw catalog change and are accepted after a look at the difference.
- [ ] 4. Run a fork (`crates/forge_app/src/tool_registry.rs`, `agent_executor.rs`, `app.rs`). Depends on 2.
  - The fork gets the copied context unchanged, with one more user message that holds a notice and the task. System prompt, tools, model, agent and the conversation ID in the context stay those of the parent. The ID becomes the `prompt_cache_key` of Responses requests and the `session_id` header of Codex.
  - It has its own stored conversation and takes over which files were read, so it can edit them. Only its last message returns to the parent.
  - Tests: the context of a fork differs only by the added message, the mark, the initiator and the cleared token counts; a task with `<` and `]]>` stays as written; the files read by the parent are known to the fork.
- [ ] 5. Refuse with a clear error, before anything starts: a fork while the setting is off, with `session_id`, with another agent, or from a subagent (`crates/forge_app/src/error.rs`, `tool_registry.rs`). Also refuse to continue a finished fork with its `session_id`, because another agent could send the copied history to another provider. For this, the context of a fork is marked with a new field `fork` (`crates/forge_domain/src/context.rs:430`), stored in the JSON of the context (`crates/forge_repo/src/conversation/conversation_record.rs:767`, no migration) and absent in existing records. The check belongs where the conversation is loaded (`crates/forge_app/src/agent_executor.rs:89`) and does not depend on the setting or the caller. Depends on 1 and 4.
  - Tests: one case for each refusal; the mark survives storing and cloning; a fresh agent and its clone can still be resumed.
- [ ] 6. Document the setting as experimental: the key in `docs/configuration.md`, the parameter in the section `task` of `docs/tools.md`, one sentence in `docs/customization.md` where delegation is described, and in `docs/security-and-privacy.md` that a fork stores a copy of the conversation. Name the cost, the untested providers and that parallel forks can change the same files.
- [ ] 7. Try both states with a temporary data directory, then run all quality checks. Record the decision in `docs/decisions/` and remove this plan before the merge.

## Verification Criteria

- Without the setting, the definition of `task` that is sent differs from `main` only by the removed line.
- With `WISSETTY_FORK_SUBAGENT=true`, a fork edits a file that only the parent has read, without reading it again, and uses a decision that is not in its task.
- The first request of the fork starts with the messages, system prompt and tools of the last request of the parent, compared in the recorded requests without the cache markers, which move to the last message, and unless the fork is compacted.
- Each refusal in task 5 returns its own error to the model, and the conversation goes on.
- All quality checks pass.

## Decisions

- **Off by default:** the choice between the two modes is not reliable enough. With the description of the prototype, the model chose `fork` where it was expected in 11 of 18 runs on a local Qwen model and in 6 of 8 on GLM-5.3, where the other 2 timed out (before: 4 of 18 and 2 of 7). It chose `fork` wrongly in 2 of 28 runs.
- **A configuration key, not a variable of its own:** every key has a variable already, so no new mechanism is needed.
- **Hidden from the model when off, and also refused:** a parameter that cannot be used costs tokens and invites errors. A model can still send it, for example from an older conversation.
- **The last sent context is copied, not the stored one:** the prefix must be identical for the prompt cache. On GLM-5.3 the first request of each of four forks read 16,896 of about 17,000 prompt tokens of the parent from the cache.
- **A stored mark for forks:** the IDs in the context also differ in clones, so they do not identify a fork.
- **`task` stays in the tool list of a fork** and is refused when it asks for a fork, because removing it would change the prefix.

## Potential Risks and Mitigations

1. **Anthropic and OpenAI were not tested.** Anthropic can refuse a request when earlier content with thinking blocks was changed.
   Mitigation: the prefix is sent unchanged, the setting is off by default, and the documentation says what was tested.
2. **A fork carries the whole history in every step and costs more in long conversations.**
   Mitigation: `fresh` stays the default value and the documentation names the cost.
3. **The added message can start a compaction at the first request of the fork,** through a limit or `on_turn_end`.
   Mitigation: known limit. The fork then works with the summary and loses the cache.
4. **Parallel forks can edit the same file.**
   Mitigation: known limit, as for parallel agents today.

## Alternative Approaches

1. History as text in the prompt of a fresh agent: allows another model, but cannot use the prompt cache.
2. A separate tool for forks: changes the tool list and duplicates `task`.
