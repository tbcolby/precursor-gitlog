# Git Log Viewer

A git commit log browser for the [Precursor](https://precursor.dev) handheld, with sample commits, detail view, and keyword search on the 336x536 monochrome 1-bit display.

## Features

- **Commit list** — Scrollable list showing hash prefix, message, author, and date
- **Detail view** — Full commit hash, author, date, and message
- **Keyword search** — Case-insensitive filter across messages, authors, and hashes
- **Git log parser** — Parses standard `git log` output format
- **10 sample commits** — Demo data for offline browsing

## Architecture

- `gitlog.rs` — Commit struct, git log parser, sample data
- `app.rs` — 3-state machine (CommitList → CommitDetail, Search)
- `ui.rs` — Commit list with metadata, detail view, search input
- `main.rs` — Standard Xous event loop

## Controls

| Key | Action |
|-----|--------|
| Up/Down | Scroll commit list |
| Enter/Right | View commit detail |
| Left/Backspace | Back to list |
| / | Search/filter commits |
| Menu (∴) | Quit |

---

## Development

This app was developed using the methodology described in [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit) — an LLM-assisted approach to Precursor app development on macOS ARM64.

---

## Author

Made by Tyler Colby — [Colby's Data Movers, LLC](https://colbysdatamovers.com)

Contact: [tyler@colbysdatamovers.com](mailto:tyler@colbysdatamovers.com) | [GitHub Issues](https://github.com/tbcolby/precursor-gitlog/issues)

---

## License

Licensed under the Apache License, Version 2.0.

See [LICENSE](LICENSE) for the full text.
