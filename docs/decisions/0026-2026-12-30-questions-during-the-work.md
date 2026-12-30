# 0026: Questions during the work are an experiment with their own tool

- **Date:** 2026-12-30
- **Status:** in force
- **Source:** [#285](https://github.com/aigentist/wissetty/issues/285)

## Decision

With `ask_user = true`, the built-in agents get the tool `ask_user`. It asks one question with options and returns the answer to the model, which continues in the same turn. The setting is off by default, and without it the model does not see the tool. Only the agent of the main conversation can ask. A cancelled question ends the turn.

## Reasons

- `followup` ends the turn after the answer, is subject to the time limit for tools and allows no own answer once there are options. Custom agents may rely on this.
- One field, `first_is_recommended`, marks the recommendation. So at most one option can be recommended, and it is always the first, without a check or sorting.
- If nobody can answer, the model gets an ordinary result and no error, because errors ask it to try again.
- A user who cancels a question wants to say something else. Therefore neither the later calls of the same answer run nor does the reminder of open todos continue the turn.

## Rejected

- **An extended `followup`:** end of turn, time limit, parameters and terminal use would each need a condition on the setting. Prompts, service and summary are shared instead.
- **A mark on each option:** it allows several recommendations and needs sorting.
- **On by default:** it is not known how often real models ask.

## Consequences

- Before the setting is turned on by default, the tool must be tried with real models, and it must be decided whether `followup` is still needed.
- Text inputs use the alternate screen of the terminal. A tool that opens one must wait until the UI has printed what was sent before, otherwise the text is lost.
- Subagents of the same answer start before the other tools, so a cancelled question does not stop them.
