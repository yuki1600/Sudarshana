"""Refresh data/zoneinfo, the app's copy of the IANA time zone database, from the tzdata package.

The server's zoneinfo (server/__init__.py) and the engine (web and desktop) both read this copy, so a birth's zone is
the same on every platform whatever the computer's own tz files say. Run after `pip install -U tzdata`:

    .venv/bin/python tools/zoneinfo.py
"""
import os
import shutil

import tzdata

SRC = os.path.join(os.path.dirname(tzdata.__file__), "zoneinfo")
DEST = os.path.normpath(os.path.join(os.path.dirname(__file__), "..", "data", "zoneinfo"))


def main() -> None:
    if os.path.isdir(DEST):
        shutil.rmtree(DEST)
    shutil.copytree(SRC, DEST, ignore=shutil.ignore_patterns("__init__.py", "__pycache__"))
    with open(os.path.join(DEST, "VERSION"), "w") as f:
        f.write(tzdata.IANA_VERSION + "\n")
    n = sum(len(files) for _, _, files in os.walk(DEST))
    print("data/zoneinfo: IANA %s, %d files" % (tzdata.IANA_VERSION, n))


if __name__ == "__main__":
    main()
