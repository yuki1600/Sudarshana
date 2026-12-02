"""The Rust engine (../engine, server/engine.py): its routes answer as the Python's do, behind the same gate, and hand back
what they can't answer; its ephemeris gives the Python's numbers. PLATFORM_PLAN.md section 8 (the parity rule)."""
import dataclasses
import itertools
import json
import os
import re
import unittest
from unittest import mock

from fastapi.testclient import TestClient

from core_logic import ephemeris as E
from server import auth, engine, settings
from server.app import app, main

HAVE = engine.ENGINE is not None
SERVE_RS = os.path.join(os.path.dirname(__file__), "..", "..", "..", "desktop", "src-tauri", "src", "serve.rs")


def client():
    return TestClient(app, base_url="http://127.0.0.1:8000")


class TestSchemaFile(unittest.TestCase):
    def test_schema_file_is_current(self):
        # the table the engine validates settings against is the Python's; after changing OPTIONS: python -m server.settings
        with open(settings.SCHEMA_FILE, encoding="utf-8") as f:
            on_disk = json.load(f)
        pinned = {o["key"]: o["default"] for o in settings.OPTIONS}   # the tests' pinned defaults aside
        for g in on_disk:
            for o in g["options"]:
                o["default"] = pinned[o["key"]]
        self.assertEqual(on_disk, json.loads(json.dumps(settings.schema())))


class TestDesktopCsp(unittest.TestCase):
    @unittest.skipUnless(os.path.isfile(SERVE_RS), "no desktop/ beside webos/")
    def test_the_desktop_app_sends_the_web_apps_csp(self):
        # desktop/src-tauri/src/serve.rs CSP: a Rust string literal, a backslash at a line's end joining the next line
        src = open(SERVE_RS, encoding="utf-8").read()
        literal = re.search(r'pub const CSP: &str = "((?:[^"\\]|\\.|\\\n)*)";', src, re.S).group(1)
        self.assertEqual(re.sub(r"\\\n\s*", "", literal), main.CSP)


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestEngine(unittest.TestCase):
    def test_routes_answer_as_the_python(self):
        r = client().get("/api/settings/schema")
        self.assertEqual(r.status_code, 200)
        self.assertEqual(r.json(), json.loads(json.dumps(settings.schema())))   # with the tests' pinned defaults too
        self.assertIn(("GET", "/api/sky"), engine.ENGINE.routes())

    def test_sky(self):
        r = client().get("/api/sky")
        self.assertEqual(r.status_code, 200)
        self.assertEqual(list(r.json()), ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"])
        self.assertTrue(all(0 <= p["lon"] < 360 and isinstance(p["retrograde"], bool) for p in r.json().values()))
        self.assertIn("content-security-policy", r.headers)   # the site's headers on the engine's answers too

    def test_sign_in_gate_still_applies(self):
        with mock.patch.object(auth, "REQUIRED", True):
            self.assertEqual(client().get("/api/settings/schema").status_code, 401)
            self.assertEqual(client().get("/api/sky").status_code, 200)   # public, as before

    def test_declined_requests_reach_the_python(self):
        # an engine that serves a route but declines the request: the Python route answers, with the body it was sent
        fake = mock.Mock(serves=lambda method, path: path == "/api/ini/parse", handle=lambda *a: None)
        with mock.patch.object(engine, "ENGINE", fake):
            r = client().post("/api/ini/parse", json={"content": "[Settings]\nAyanamsa=1\n"})
        self.assertEqual(r.status_code, 200)

    def test_off_switch(self):
        with mock.patch.object(engine, "ON", False), mock.patch.object(engine.ENGINE, "handle", side_effect=AssertionError):
            self.assertEqual(client().get("/api/settings/schema").status_code, 200)

    def test_planet_positions_are_the_pythons(self):
        # every ayanamsa, both node types, both ephemerides, Swiss Ephemeris 2.02, topocentric, apparent with refraction,
        # over five millennia: the same numbers to the last bit
        birth = E.BirthData(1990, 5, 17, 14.5, 5.5, 77.59, 12.97, 920.0, True, "", 1010.0, 25.0)
        jds = (2451545.0, 2460646.6, 2415020.5, 2299160.5, 2000000.5, 2600000.5)
        variants = ({}, {"nodes": "true", "swisseph_202": True}, {"topocentric": True}, {"true_positions": False, "apparent_refraction": True},
                    {"no_nutation": True, "no_aberration": True}, {"ephemeris": "xalen", "topocentric": True}, {"custom_star_fixed_plane": True})
        keys = [a["key"] for a in E.AYANAMSAS if a["key"] != "SSS"]
        for key, var, jd in itertools.product(keys, variants, jds):
            cfg = dataclasses.replace(E.EphemerisConfig(), ayanamsa=key, custom_star=",alVir" if key == "CUSTOM_STAR" else None, **var)
            try:
                want = E.planet_positions(jd, cfg, birth, include_outer=True)
            except E.EphemerisUnavailable:
                continue   # XALEN without its kernel on this machine
            got = json.loads(engine.ENGINE.planet_positions(jd, json.dumps(dataclasses.asdict(cfg)), json.dumps(dataclasses.asdict(birth)), True))
            self.assertEqual(got, json.loads(json.dumps(want)), (key, var, jd))

    def test_surya_siddhanta_is_left_to_the_python(self):
        cfg = dataclasses.replace(E.EphemerisConfig(), siddhanta=1)
        with self.assertRaisesRegex(ValueError, "not in the engine yet"):
            engine.ENGINE.planet_positions(2451545.0, json.dumps(dataclasses.asdict(cfg)))


if __name__ == "__main__":
    unittest.main()
