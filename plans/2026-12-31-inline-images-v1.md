# Show images in the terminal

## Objective

Issue #380: a user of Kitty or Ghostty sees attached images, images that the agent reads and local images of an answer in the conversation instead of only a placeholder. The feature is an experiment, off by default.

## Out of Scope

- Animation (a GIF shows its first frame), Sixel, pasting from the clipboard, PDF.
- Terminals other than Kitty 0.30 or later and Ghostty. Others keep the placeholder.
- Windows, where neither terminal runs.
- Pictures inside reasoning, and in commands that show an old answer again.

## Status

- Done: feasibility checked with Kitty 0.32.2 under Xvfb, directly and in tmux 3.4. Tasks 1 to 7
- Next: task 8
- Open questions: none

## Implementation Plan

- [x] 1. Add the experiment `InlineImages` ("Images in the terminal") with the setting `inline_images`: `crates/forge_domain/src/experiment.rs`, `crates/forge_config/src/config.rs`, `crates/forge_config/.wissetty.toml`, `wissetty.schema.json`. The existing tests for experiments and the schema prove it.
- [x] 2. Add the module `crates/forge_main/src/inline_image.rs` with the detection. It runs only when stdout is the controlling terminal and this program is its foreground job, so it asks the terminal on which it draws. It asks for the name (XTVERSION) and the device attributes, without echo and line mode but with signals, reads until the second answer or for at most one second, and restores the settings. For Kitty 0.30 or later (0.29.0 shows placeholders wrongly) and Ghostty it then sends the graphics query of the issue; the answer OK means direct drawing. This result is kept for the process. When the answer is tmux, every message asks tmux again, with a time limit, for `allow-passthrough` of `TMUX_PANE` and `client_termtype` of all clients of its session. Drawing needs passthrough and only supported clients. Otherwise no pictures. Tests: tables of answers here, the query itself in task 6.
- [x] 3. Add the drawing to the same module. Decode PNG, JPEG, WebP and the first frame of a GIF with the `image` crate, apply the EXIF orientation, shrink to the shown size and encode as PNG. Never enlarge; at most the size of the terminal, 100 columns and 20 rows. Send base64 parts of at most 4096 characters as a virtual placement with answers switched off, then the rows of Unicode placeholders. In tmux wrap every graphics sequence for passthrough. The id is random and uses a colour from 16 to 255 and the third diacritic, because tmux can change 24-bit colours. Tests: the exact sequences with and without tmux, sizes, each format, a broken file and a picture over the limit.
- [x] 4. Let `StreamdownRenderer` (`crates/forge_markdown_stream/src/lib.rs`) collect the addresses of the images in what it has rendered, from paragraphs, headings, lists, quotes and tables, but not code. This is an option, off by default. With it, the placeholder of a remote image also shows its URL as plain text without control characters. Tests for each kind of block, for chunks and for the unchanged default.
- [x] 5. Show the pictures in `crates/forge_main`; depends on 1 to 4. `UI` detects the terminal at the first message with the experiment on, before the key listener starts. Pictures always go on their own rows, through the spinner. `terminal_output.rs` leaves out these rows, which would crowd the text of the pane out of the next prompt. Tests: that, and task 6.
  - attachments of the message, before the request, and of a queued message when it is queued
  - images in the result of a tool, at `ChatResponse::ToolCallEnd`, also of MCP tools and subagents
  - local images of an answer, after the line or table that has them, in `crates/forge_main/src/stream_renderer.rs`; only regular files, relative to the working directory or absolute, nothing with a URL scheme or `//host`, and nothing in the restricted mode
  - A picture that cannot be read or decoded is left out with a debug log; it never ends the turn.
- [x] 6. Add `crates/forge_main/tests/inline_images.rs`, which runs the real program in a pseudo-terminal that answers the queries, with the scripted provider of `crates/forge_main/tests/message_while_working.rs`: it covers the criteria below, except the screenshots.
- [x] 7. Write `docs/experimental/images.md` with the use, tmux setting, privacy and limits, and update `docs/security-and-privacy.md`, `docs/experimental/README.md` and `docs/configuration.md`.
- [ ] 8. Run all quality checks and the trials in Kitty under Xvfb. Give the user the `scripts/dev.sh` command and a scenario, who tries it before a pull request (label `type: experimental`) exists. After the approval, move the decisions to `docs/decisions/` and remove this plan.

## Verification Criteria

- Screenshots of Kitty show an attachment, a `read` image and a local image of an answer, directly and in tmux with passthrough.
- In tmux without passthrough and in an unknown terminal the text has the placeholder and no graphics sequence.
- A remote image is never requested and its URL is visible.
- With output to a pipe or the experiment off, neither a query for images nor a graphics sequence is written.
- `:experiments` lists the experiment as off by default.
- Ghostty is not installed here, and installing it is up to the user, whose scenario has a step for it, with the version and the width of a picture (Ghostty issue 13056). Until then the page and the report say that it is not tried.

## Decisions

- The graphics query of the issue is not enough: terminals without placeholders can answer OK as well, and Kitty 0.32.2 does not know the newer query for placeholders. So the name decides first. The graphics query is not sent before, because tmux takes it for a new pane title. Through tmux the name alone decides, without an answer that could arrive late as typed keys.
- Detection at the first message, not at the start: commands without a conversation cost nothing, and the experiment can be switched in a running session.
- Placeholders also outside tmux: one way of drawing; the picture scrolls with the text.
- The picture is always encoded again: one format, less data over SSH, no metadata.
- In the restricted mode local images of an answer keep the placeholder. The agent chooses these paths, and asking for permission only for a picture is not worth it.

## Potential Risks and Mitigations

1. **The answer to a query arrives as typed keys**
   Mitigation: the device attributes end the wait, and pictures are sent with answers switched off.
2. **A harmful image file exhausts the memory**
   Mitigation: limits for file size (`max_file_size_bytes`; the limit of `read` would skip screenshots), dimensions (20,000 pixels) and decoder memory (256 MiB). Tool results are in memory already.
3. **Known limits**
   Mitigation: documented. The picture of an attachment shows the file at the time of writing, also when a hook then stops the message. A picture is empty when its tmux window was not visible while it was sent. A window linked into another tmux session shows wrong characters in an unsupported terminal there. A narrower window breaks old pictures. Ghostty with graphics switched off in tmux shows empty rows. Keys typed during the query are lost, as with the existing query for colours. A URL in a first-level heading is in capitals, like that of a link today.
