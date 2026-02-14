# Git Log Viewer — Agent Evolution Report
## Agents Used
1. **ideation.md** — Commit display, search UX
2. **architecture.md** — List/detail state machine, parser
3. **encoding.md** — Git log format parsing
## New Patterns
- **Git log parser**: Line-by-line state machine parsing standard `git log` output into Commit structs.
- **Case-insensitive search**: Manual char-by-char lowering for `no_std` substring matching.
## Metrics
| Metric | Value |
|--------|-------|
| Source files | 4 |
| Estimated LOC | ~450 |
| States | 3 |
| Sample commits | 10 |
