# Contributing

Bug reports are the most useful thing right now. Say what file it was and what you expected. Don't post your API key,
and check screenshots for it too.

Questions and opinions go to [Discussions](../../discussions). Please keep to the [code of conduct](CODE_OF_CONDUCT.md).

## Code

- `crates/core` does the work: scanning, previews, AI, metadata, history, CSV
- `src-tauri` is the window and the commands between it and the core
- `src` is the interface
- `installer` and `scripts` build and test the Windows installer

A file goes through `scan`, `preview`, `ai`, `write` and `history`. Each is a module in `crates/core/src`.

Run these before you open a pull request. `scripts/test-tools.sh` downloads the FFmpeg and ExifTool that ship with the app.

```bash
PATH="$(scripts/test-tools.sh):$PATH" cargo test -p kadrigo-core
cargo clippy --workspace --all-targets
npm run build
```

Please keep two things true: originals are never written to, and a copy gets its final name only after it has been
checked.
