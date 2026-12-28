# Send "thinking off" to DeepSeek, Requesty, Copilot and NVIDIA

## Objective

Issue #182: when the user turns thinking off, the request to some providers says nothing about it, so the model thinks anyway. Pull request #260 fixed z.ai. This plan sends the setting to DeepSeek, Requesty, GitHub Copilot and NVIDIA, but only where the documentation of the provider says that the value is accepted and means "off".

## Out of Scope

- Providers that the issue excludes: the OpenAI Responses API of OpenAI and Codex, and OpenRouter.
- Changes to effort levels other than "off".
- DeepSeek models on OpenCode Go: its catalogue lists no `none` for them, and no other switch is confirmed.

## Status

- **Done:** research of the provider documentation.
- **Next:** review of the plan, then task 1.
- **Open questions:** none.

## Implementation Plan

- [ ] 1. In `crates/forge_app/src/dto/openai/transformers/pipeline.rs` add DeepSeek, Requesty and NVIDIA to `needs_reasoning_off`. `SetReasoningEffort` already writes `reasoning_effort: none`, which is right for DeepSeek and for Requesty models other than Claude. Proof: a pipeline test for DeepSeek and one for a Requesty model, and the orchestrator test `test_only_some_providers_are_told_that_reasoning_is_off` with the new providers.
- [ ] 2. In the same file do not apply `SetReasoningEffort` when thinking is off, the provider is Requesty and the model id contains `claude`. The leftover `reasoning` is already removed later by `MakeOpenAiCompat`. Proof: a pipeline test that such a request has neither field, and that an effort other than off is still sent.
- [ ] 3. Add an optional `chat_template_kwargs` field to `Request` in `crates/forge_app/src/dto/openai/request.rs`. For NVIDIA with thinking off, a small transformer sends `enable_thinking: false` in it when the model id contains `nemotron-3`, and `SetReasoningEffort` is not applied for any NVIDIA model. Proof: pipeline tests for a Nemotron 3 model, for another NVIDIA model (no field at all) and for an effort other than off (unchanged).
- [ ] 4. Add a flag to `Model` in `crates/forge_domain/src/model.rs` that says that the model accepts the effort `none`, with a serde default because model lists are cached on disk. Fill it in `crates/forge_app/src/dto/openai/copilot_model.rs` from the effort levels that Copilot advertises. Proof: conversion tests with and without `none` in the list, and a test that an entry without the flag can be read.
- [ ] 5. In `execute_chat_turn` in `crates/forge_app/src/orch.rs` keep the setting for GitHub Copilot when the current model has the flag, as the effort `none`. The Responses API path reads only the effort, so `enabled: false` alone, or together with an effort, would not turn thinking off. Proof: orchestrator tests for a Copilot model with the flag, with `enabled: false` and an effort of `high`, and for one without the flag.
- [ ] 6. Update the paragraph on effort in `docs/providers.md`: which providers are told that thinking is off, and the known limits. Proof: compare it with the code of tasks 1 to 5.

## Verification Criteria

- With thinking off, DeepSeek and Requesty (not Claude) get `reasoning_effort: none`, Nemotron 3 on NVIDIA gets `enable_thinking: false`, and Copilot models that advertise `none` get the effort `none`.
- With thinking off, all other models of these providers get the same request as before.
- With thinking on, no request changes.
- All checks of `run-quality-check` pass.

## Decisions

- DeepSeek documents `none` as a value of `reasoning_effort` that disables thinking, so its `thinking` object is not needed.
- Requesty converts `none` for Claude models into a thinking budget of 1024 tokens, which turns thinking on. Saying nothing is right there.
- Copilot checks the effort for each model and answers with status 400 when it is not listed. The list that Copilot sends decides, not model names in the code.
- NVIDIA documents `chat_template_kwargs` with `enable_thinking` for the Nemotron 3 family. For its other models no common switch is documented.
- No provider was called with a real key. The values come from documentation.

## Potential Risks and Mitigations

1. **[NVIDIA rejects the new field for a future Nemotron 3 model]**
   Mitigation: it is sent only when the user turns thinking off, and only for this family.
2. **[A cached Copilot model list has no flag yet]**
   Mitigation: the default is "not accepted", so the request stays as before until the list is loaded again.

## Alternative Approaches

1. Send `reasoning_effort: none` to every provider: rejected, because Copilot answers with an error and Requesty turns thinking on for Claude.
2. List the Copilot models with `none` in the code: rejected, because the list changes with each new model.
