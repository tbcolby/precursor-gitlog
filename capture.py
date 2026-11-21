"""Renode capture sequence for Git Log Viewer.

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app gitlog --script ../precursor-gitlog/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
Shows the built-in sample log (no network in Renode). Not yet run.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    shot("01_list.png")
    ctl.timed_key("Down", after=1.0)
    ctl.timed_key("Down", after=1.0)
    shot("02_moved.png")
    ctl.inject_line("")  # Enter: open the commit
    ctl.sleep(1.0)
    shot("03_detail.png")
    ctl.timed_key("BackSpace", after=1.0)
    ctl.timed_key("F1", after=1.5)  # import screen with a one-time code (starts listening)
    shot("04_import.png")
    ctl.timed_key("BackSpace", after=1.0)  # cancel and stop listening
    return failures
