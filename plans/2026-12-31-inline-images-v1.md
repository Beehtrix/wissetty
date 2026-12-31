# Show images in the terminal

## Objective

Issue #380: a user of Kitty or Ghostty sees attached images, images that the agent reads and local images of an answer in the conversation instead of only a placeholder. The feature is an experiment, off by default.

## Out of Scope

- Animation (a GIF shows its first frame), Sixel, pasting from the clipboard, PDF.
- Terminals other than Kitty 0.30 or later and Ghostty. Others keep the placeholder.
- Windows, where neither terminal runs.
- Pictures inside reasoning, and in commands that show an old answer again.

## Status

- Done: feasibility checked with Kitty 0.32.2 under Xvfb, directly and in tmux 3.4; code, tests and docs
- Next: trial by the user
- Open questions: Codex ended round 10 with NO-GO because of the linked tmux window under Known limits. User decides

## Implementation Plan

- [x] 1. Add the experiment `InlineImages` ("Images in the terminal") with the setting `inline_images`: `crates/forge_domain/src/experiment.rs`, `crates/forge_config/src/config.rs`, `crates/forge_config/.wissetty.toml`, `wissetty.schema.json`. Existing tests prove it.
- [x] 2. Add the module `crates/forge_main/src/inline_image.rs` with the detection. It runs only when stdout is the controlling terminal and this program is its foreground job, so it asks the terminal on which it draws. It asks for the name (XTVERSION) and the device attributes, without echo and line mode but with signals, reads until the second answer or for at most one second in all, and restores the settings, before Ctrl+C takes effect. For Kitty 0.30 or later (0.29.0 shows placeholders wrongly) and Ghostty it then sends the graphics query of the issue; the answer OK means direct drawing. This is kept for the process. When the answer is tmux, every message asks tmux again, with a time limit, for `allow-passthrough` of `TMUX_PANE` and `client_termtype` of all clients of its session. Drawing needs passthrough and only supported clients. Tests: tables of answers here, the query itself in task 6.
- [x] 3. Add the drawing to the same module. Decode PNG, JPEG, WebP and the first frame of a GIF with the `image` crate, apply the EXIF orientation, shrink to the shown size and encode as PNG. Never enlarge; at most the size of the terminal, 100 columns and 20 rows. Send base64 parts of at most 4096 characters as a virtual placement with answers switched off, then the rows of Unicode placeholders. In tmux wrap every graphics sequence for passthrough. The ids count up from a random start and use a colour from 16 to 255 and the third diacritic, because tmux can change 24-bit colours. Tests: the exact sequences with and without tmux, sizes, each format, a broken file and a picture over the limit.
- [x] 4. Let `StreamdownRenderer` (`crates/forge_markdown_stream/src/lib.rs`) collect the addresses of the images in what it has rendered, from paragraphs, headings, lists, quotes and tables, but not code. This is an option, off by default. With it, a remote image also shows its URL as plain text without control characters, its case kept in headings. Tests for each kind of block, for chunks and for the unchanged default.
- [x] 5. Show the pictures in `crates/forge_main`; depends on 1 to 4. `UI` detects the terminal at the first message with the experiment on, before the key listener starts. Pictures always go on their own rows, through the spinner. `terminal_output.rs` leaves out these rows and reads more history, because they would crowd the text of the pane out of the next prompt. Tests: that, and task 6.
  - attachments of the message, before the request, and of a queued message when it is queued
  - images in the result of a tool, at `ChatResponse::ToolCallEnd`, also of MCP tools and subagents
  - local images of an answer, after the line or table that has them, in `crates/forge_main/src/stream_renderer.rs`; only regular files, relative to the working directory or absolute, also with escapes such as `%20`, nothing with `://` or `//host`, and nothing in the restricted mode
  - A picture that cannot be read or decoded is left out with a debug log; it never ends the turn.
- [x] 6. Add `crates/forge_main/tests/inline_images.rs`, which runs the real program in a pseudo-terminal that answers the queries, with the scripted provider: images, tmux, unknown terminal, pipe, setting off and no request for the remote image.
- [x] 7. Write `docs/experimental/images.md` with the use, tmux setting, privacy and limits, and update `docs/security-and-privacy.md`, `docs/experimental/README.md` and `docs/configuration.md`.
- [ ] 8. Run all quality checks and the trials in Kitty under Xvfb. Give the user the `scripts/dev.sh` command and a scenario, who tries it before a pull request (label `type: experimental`) exists. After the approval, move the decisions to `docs/decisions/` and remove this plan.

## Verification Criteria

- Screenshots of Kitty show an attachment, a `read` image and a local image of an answer, directly and in tmux with passthrough.
- In tmux without passthrough and in an unknown terminal the text has the placeholder and no graphics sequence.
- A remote image is never requested and its URL is visible.
- With output to a pipe or the experiment off, neither a query for images nor a graphics sequence is written.
- `:experiments` lists the experiment as off by default.
- Ghostty is not installed here, and installing it is up to the user, whose scenario checks the width of a wide picture (4:1) directly and in tmux and notes the version (issue 13056).

## Decisions

- The graphics query of the issue is not enough: terminals without placeholders can answer OK as well, and Kitty 0.32.2 does not know the newer query for placeholders. So the name decides first. The graphics query is not sent before, because tmux takes it for a new pane title. Through tmux the name alone decides, without an answer that could arrive late as typed keys.
- Detection at the first message: other commands cost nothing, and the experiment can be switched in a running session.
- Placeholders also outside tmux: they scroll with the text.
- Pictures are always encoded again: less data, no metadata.
- In the restricted mode local images of an answer keep the placeholder, because the agent chooses these paths.

## Potential Risks and Mitigations

1. **The answer to a query arrives as typed keys**
   Mitigation: the device attributes end the wait; pictures are sent without answers.
2. **A harmful image file exhausts the memory**
   Mitigation: limits for file size (`max_file_size_bytes`; the limit of `read` would skip screenshots), dimensions (20,000 pixels) and decoder memory (256 MiB). Rejected: a limit for tool results, which memory already holds as larger base64, and a guard for a file swapped for a pipe.
3. **Known limits**
   Mitigation: documented. The picture of an attachment shows the file at the time of writing, also when a hook then stops the message. A picture is empty when its tmux window was not visible while it was sent. A window linked into another tmux session shows wrong characters in an unsupported terminal there. A narrower window breaks old pictures. Keys typed during the query are lost, and an answer after more than a second can arrive as typed keys. Passthrough switched off during a turn counts from the next message.
