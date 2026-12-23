# Spool

Inspect Claude Code, Codex and Oh My Pi (OMP) JSONL sessions locally. Spool reads files without calling a model, contacting a service or writing an index.

## Try it

Install [rustup](https://rustup.rs/), then run from the checkout:

~~~sh
cargo run --locked -- timeline tests/fixtures/claude.jsonl
cargo install --locked --path .
spool sessions ~/.codex/sessions
spool sessions ~/.claude/projects
spool sessions ~/.omp/agent/sessions
spool show tests/fixtures/omp.jsonl
spool tools tests/fixtures/codex.jsonl
spool export tests/fixtures/claude.jsonl --format markdown
spool export tests/fixtures/omp.jsonl | jq 'select(.kind == "tool_call")'
~~~

Use a path from the recursive file listing with any single-file command. The listing finds candidate .jsonl files, not just valid sessions. Detection uses the first nonblank record. For a partial log or unfamiliar header, supply e.g. `--harness codex`. Use claude, codex or omp.

## Reading the output

Timeline and tools print source line, timestamp when present, event kind, call ID and escaped text, separated by tabs. Order is physical file order, not reconstructed branches. Show counts nonblank records, messages with text (once per record), individual calls and results. Codex uses response items for chat, not duplicate event notifications.

JSONL export emits one object per event. Each includes harness, line, timestamp, kind, call_id, text and raw (the parsed source object). A mixed message produces multiple events with the same line and raw object. Unsupported records appear as other. Markdown is a readable projection, not a resumable session. No export is redacted: treat logs and Markdown as sensitive, untrusted content.

Processing uses one record at a time. Empty files and malformed JSON fail with a nonzero status; a streaming command may already have printed prior events. Check exit status before using an export.

## Development

Run `cargo fmt --check` and `cargo test --locked`. The three synthetic fixtures represent the same conversation in different formats. MIT licensed.
