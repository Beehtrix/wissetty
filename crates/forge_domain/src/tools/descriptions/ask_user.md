Asks the user one question and waits for the answer. You get the answer as the result and continue your work in the same turn.

When to use it:
- The answer changes what you do next, and you cannot find it out yourself from the request, the files or the results of other tools.
- Several ways are reasonable and the choice belongs to the user, for example between designs with different trade-offs, or before work that is hard to undo.

When NOT to use it:
- You can find out the answer yourself, or there is an obvious default. Take it and mention it in your final answer.
- To ask whether you should continue or whether your work is fine.

How to ask:
- Ask one question per call. Offer 2 to 5 different options where you can. Without options the user types the answer.
- Keep labels to a few words. Use the description for the consequence of the option, in one short sentence.
- If you recommend an option, put it first and set `first_is_recommended`. Do not write "recommended" yourself.
- Do not add an option like "Other". The user can always type an own answer.
- Set `multiple` only when several options can apply together.
- Only the agent of the main conversation can ask. If the result says that nobody can answer, do not ask again.
