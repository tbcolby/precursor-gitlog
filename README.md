# Git Log Viewer

Browse a `git log` on the [Precursor](https://precursor.dev) handheld: a commit list, a detail screen with the full message, and a filter over hash, refs, author and message.

**There is no git on the device.** Precursor has no git, no repository and no filesystem to read one from. A log gets onto the device in one way: you send `git log` output to it over your local network, with a one-time code (see "Importing"). Until you do, the app shows a built-in **sample** log of invented commits, and says "(sample)" in the title bar.

Version 0.2. Not yet run on Renode or hardware: `capture.py` is written but unrun, and there are no screenshots yet.

## Features

- Parses the default `git log` format, `--format=fuller`, `--stat` and `-p` output (the stat and diff parts are skipped) and `--oneline`. LF and CRLF.
- List of `hash subject`, with the author and date of the selected commit underneath.
- Detail screen: full hash, ref decorations (`HEAD -> main, tag: v1`), merge parents, author, email, normalised date and the whole message, word-wrapped and scrollable. Left and Right step to the previous and next commit.
- A subject wrapped over several lines is joined into one, as git does.
- Filter (case-insensitive) over hash, refs, author, email and message.
- Up to 2000 commits and 64 KB of log text. Larger input is cut (the partial last line is dropped) and the status line says so.
- The imported log is kept in the PDDB and shown again at the next start. F3 on the list goes back to the sample.

## Importing

Press F1 (or `i`) on the list. The device shows a six-digit code from the hardware TRNG and a command to run on a computer on the same network:

```bash
(echo 123456; git log) | nc <device-ip> 7880
(echo 123456; git log --oneline -n 200) | nc <device-ip> 7880    # shorter
```

Nothing listens until you press F1. The listener stops when the import finishes, when you cancel (Backspace or F4), when the app quits, or after two minutes. Three wrong codes end it. The code only keeps other hosts from injecting a log. **It is not encryption**: the code and the log cross the network in plain text, so anyone who can watch your traffic can read both. Do not send a log you would not put on that network. (Find the device IP in the Precursor network settings.)

An import that contains no recognisable commits is rejected and nothing is replaced.

## Keys

The `∴` menu key belongs to the OS and is not used.

| Screen | Keys |
|---|---|
| List | Up/Down move; Enter or Right open; `/` or F2 filter; F1 or `i` import; F3 back to the sample; Backspace clears an active filter, then quits; F4 quit |
| Detail | Up/Down scroll; Left/Right previous/next commit; Backspace or F4 back |
| Filter | type (24 characters); Enter apply; F3 clear; Backspace delete (on an empty field: cancel); F4 cancel |
| Import | Backspace or F4 cancel and stop listening |

## Storage

Dictionary `gitlog`, one key `log`: a versioned JSON record holding the log text as received. It is written only when an import succeeds, by replacing the key (delete and rewrite) in its own basis, and reloaded when the set of open PDDB bases changes. If the stored record can't be read or is from a newer version, the app shows the sample and does not save over it (an import is still shown, with "not saved").

## Known limits

- Dates are shown as git printed them, reformatted to `YYYY-MM-DD HH:MM`; the time zone is dropped, not applied. Unix-timestamp and relative dates are shown as text.
- `git log --graph` output is not parsed (graph characters precede the hash). `--pretty=format:` custom layouts are not parsed unless they look like `hash subject`.
- A one-line input needs hashes of at least 7 hex digits. `git log --oneline --decorate` prints refs where a subject could start, so in a decorated log a subject beginning with one word in parentheses, like `(fix) the parser`, is taken for a ref.
- Diffs are not shown, only messages.

## Layout

- `core/` (`gitlog-core`): `parse.rs` (parser, clipping, date normalisation), `xfer.rs` (code and handshake), `app.rs` (screen state), `sample.rs`. No Xous dependencies; 41 host tests.
- `src/`: Xous shell on `precursor-appkit`; `net.rs` is the import worker thread.
- `manifest-fragment.json`: the `gitlog` entry for `apps/manifest.json`. `capture.py`: Renode sequence (unrun).

## Build

```bash
xous-dev-toolkit/bin/integrate --xous-root ~/xous-core --grade precursor-gitlog
cd precursor-gitlog/core && cargo test
```

## Author

Made by Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License 2.0; see [LICENSE](LICENSE).
