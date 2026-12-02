"""The web server. Its zoneinfo reads the app's own copy of the IANA zones (data/zoneinfo, tools/zoneinfo.py refreshes
it), as the engine does on the web and in the desktop app, so a place's zone is the same everywhere."""
import os
import zoneinfo

ZONEINFO = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "data", "zoneinfo"))
if os.path.isdir(ZONEINFO):
    zoneinfo.reset_tzpath(to=[ZONEINFO])
