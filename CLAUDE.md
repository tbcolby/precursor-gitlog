# Git Log Viewer — Build Notes
## What This Is
Git commit log browser for Precursor.
## Key Decisions
- Git log parser handles standard `git log` output format
- Case-insensitive search across message, author, hash
- 10 sample commits for demo (can't run git on device)
- 3 states: CommitList, CommitDetail, Search
