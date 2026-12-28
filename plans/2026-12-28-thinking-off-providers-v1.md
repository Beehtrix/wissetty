# Send "thinking off" to DeepSeek, OpenCode Go, Requesty, Copilot and NVIDIA

## Objective

Issue #182: when the user turns thinking off, the request to some providers says nothing about it, so the model thinks anyway. Pull request #260 fixed z.ai. This plan sends the setting to the other providers of the issue, but only for models where there is evidence that the value is accepted and turns thinking off or down.

## Out of Scope

- Providers that the issue excludes: the OpenAI Responses API of OpenAI and Codex, and OpenRouter.
- Changes to effort levels other than "off".
- Known limits: DeepSeek V4 Pro on OpenCode Go, Claude and routing policies (`policy/...`) on Requesty, NVIDIA models that are not named in task 1 and Copilot models that do not advertise `none` get the same request as before.

## Status

- **Done:** research of the provider documentation, two reviews.
- **Next:** third review, then task 1.
- **Open questions:** none.

## Implementation Plan

- [ ] 1. In `crates/forge_app/src/dto/openai/transformers/pipeline.rs` give `needs_reasoning_off` the model id as a second argument and add: DeepSeek; OpenCode Go for `deepseek-v4-flash`; Requesty for ids that do not contain `claude` and do not start with `policy/`; NVIDIA for ids that contain `nemotron-3-nano`, `nemotron-3-ultra`, `nemotron-3.5-super-vl` or `nemotron-3.5-bolt`. For all of them except NVIDIA the existing `SetReasoningEffort` already writes `reasoning_effort: none`. Proof: the orchestrator test `test_only_some_providers_are_told_that_reasoning_is_off` covers each provider with a model that is told and, where there is one, a model that is not.
- [ ] 2. Add an optional `chat_template_kwargs` field to `Request` in `crates/forge_app/src/dto/openai/request.rs`. When thinking is off for one of these NVIDIA models, a small transformer writes `enable_thinking: false` there and removes the reasoning setting, so that `SetReasoningEffort` adds nothing. `SetReasoningEffort` stays in place for NVIDIA, so other efforts are sent as today. Proof: pipeline tests with thinking off and with the effort `high`.
- [ ] 3. Add a flag to `Model` in `crates/forge_domain/src/model.rs` that says that the model accepts the effort `none`, with a serde default because model lists are cached on disk. Fill it in `crates/forge_app/src/dto/openai/copilot_model.rs` from the effort levels that Copilot advertises. Proof: conversion tests with and without `none` in the list, and a test that an entry without the flag can be read.
- [ ] 4. In `execute_chat_turn` in `crates/forge_app/src/orch.rs` keep the setting for GitHub Copilot when the current model has the flag, as the effort `none`. The Responses API path reads only the effort, so `enabled: false` with the effort `high` would turn thinking on. Proof: orchestrator tests for a Copilot model with the flag, with `enabled: false` and the effort `high`, and for one without the flag.
- [ ] 5. Update the paragraph on effort in `docs/providers.md`: which providers are told that thinking is off, and the known limits. Proof: compare it with the code of tasks 1 to 4.

## Verification Criteria

- With thinking off, DeepSeek, DeepSeek V4 Flash on OpenCode Go and Requesty (not Claude or a policy) get `reasoning_effort: none`, the named NVIDIA models get `enable_thinking: false`, and Copilot models that advertise `none` get the effort `none`, as far as `raise_unsupported_gpt6_effort` lets it through.
- With thinking off, the known limits above get the same request as before.
- With thinking on, no request changes.
- All checks of `run-quality-check` pass.

## Decisions

- DeepSeek documents `none` as a value of `reasoning_effort` that disables thinking, so its `thinking` object is not needed.
- OpenCode Go: a user checked `reasoning_effort: none` for V4 Flash against the live gateway (anomalyco/opencode, issue 27555). There is no such check for V4 Pro.
- Requesty documents that `none` works with all models and disables reasoning or uses the smallest effort. Where a model cannot stop thinking (128 tokens on Gemini Pro, `low` on an OpenAI model it does not know) this is still the closest to what the user asked for, and less than the default that applies when nothing is sent. Claude is the exception: `none` becomes a budget of 1024 tokens, while thinking is off when nothing is sent. The id of a routing policy does not say whether it leads to Claude, so a policy gets nothing either.
- Copilot checks the effort for each model and answers with status 400 when it is not listed. The list that Copilot sends decides, not model names in the code.
- `raise_unsupported_gpt6_effort` stays as it is. The GPT-6 models known to advertise `none` are the ones it lets through; for any other the result is `low`, not an error. Skipping it for Copilot would let titles, which do not pass the orchestrator, send `none` to models that reject it.
- NVIDIA: the examples for the hosted endpoint send `chat_template_kwargs` with `enable_thinking: false`, for example for Nemotron 3 Ultra when the effort is `none`. The note in its model card that tool calls need thinking belongs to the section on running the model with SGLang, not to the hosted endpoint. Only models whose documentation was read are named.
- No provider was called with a real key.

## Potential Risks and Mitigations

1. **A named NVIDIA model rejects the new field**
   Mitigation: it is sent only when the user turns thinking off, and only to models that document it.
2. **A cached Copilot model list has no flag yet**
   Mitigation: the default is "not accepted", so the request stays as before until the list is loaded again.

## Alternative Approaches

1. Send `reasoning_effort: none` to every provider: rejected, because Copilot answers with an error and Requesty turns thinking on for Claude.
2. List the Copilot models with `none` in the code: rejected, because the list changes with each new model.
