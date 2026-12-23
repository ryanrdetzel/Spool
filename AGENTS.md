# Spool

Read README.md first. Keep CLI argument handling and presentation in src/main.rs and streaming normalization in src/lib.rs. Preserve record order, original parsed JSON, line numbers and call IDs. Do not infer missing events or count duplicate notifications as messages.

Session data is untrusted and private. Never execute logged commands or commit real transcripts. Use synthetic fixtures under tests/fixtures and test observable CLI output in tests/cli.rs. Keep commands read-only and offline.

Run cargo fmt --check and cargo test --locked before delivery. Update the README for command or output changes. Commit Cargo.lock when dependencies change.
