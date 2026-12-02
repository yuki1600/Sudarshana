"""The Rust engine (../engine, server/engine.py): its routes answer as the Python's do, behind the same gate, and hand back
what they can't answer; its ephemeris gives the Python's numbers. PLATFORM_PLAN.md section 8 (the parity rule)."""
import dataclasses
import itertools
import json
import os
import re
import unittest
import urllib.parse
from unittest import mock

from fastapi.testclient import TestClient

from core_logic import ephemeris as E
from server import auth, engine, settings
from server.app import app, main

HAVE = engine.ENGINE is not None
SERVE_RS = os.path.join(os.path.dirname(__file__), "..", "..", "..", "desktop", "src-tauri", "src", "serve.rs")


def client():
    return TestClient(app, base_url="http://127.0.0.1:8000")


def both(method: str, path: str, body=None, query: str = ""):
    """The same request answered by the engine and by the Python route (the engine switched off): (status, JSON) each.
    ``path`` decoded, as the server hands it on."""
    raw = b"" if body is None else json.dumps(body).encode()
    out = engine.ENGINE.handle(method, path, query, raw)
    assert out is not None, "the engine declined %s %s" % (method, path)
    with mock.patch.object(engine, "ON", False):
        url = urllib.parse.quote(path) + ("?" + query if query else "")
        r = client().request(method, url, content=raw, headers={"content-type": "application/json"})
    return (out[0], json.loads(out[1])), (r.status_code, r.json())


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
        with open(SERVE_RS, encoding="utf-8") as f:
            src = f.read()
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

    def test_chart_files_are_read_and_written_as_the_python(self):
        names = engine.ENGINE.handle("GET", "/api/samples", "", b"")
        self.assertEqual(both("GET", "/api/samples")[0], both("GET", "/api/samples")[1])
        for name in json.loads(names[1]):
            got, want = both("GET", "/api/samples/" + name)
            self.assertEqual(got, want, name)
            jhd = want[1]["content"]
            got, want = both("POST", "/api/jhd/parse", {"content": jhd})
            self.assertEqual(got, want, name)
            b = want[1]["birth"]
            for fmt in ("jhd", "vs"):
                req = {"birth": b, "city": "Porbandar", "country": "India", "dst": True, "gender": 1, "format": fmt, "name": name,
                       "notes": "x", "tz_standard_east": 5.0}
                got, want = both("POST", "/api/jhd/export", req)
                if fmt == "vs":   # saved a moment apart
                    got[1]["content"], want[1]["content"] = (re.sub(r'"saved_utc": "[^"]*"', "", x[1]["content"]) for x in (got, want))
                self.assertEqual(got, want, (name, fmt))
            # and the .vs file reads back as the Python reads it
            vs = json.loads(engine.ENGINE.handle("POST", "/api/jhd/export", "", json.dumps({"birth": b, "format": "vs", "name": name}).encode())[1])["content"]
            got, want = both("POST", "/api/jhd/parse", {"content": vs})
            self.assertEqual(got, want, name)
        self.assertEqual(both("GET", "/api/samples/No such chart")[0][0], 404)
        for bad in ("1\n2", "{\"format\": \"other\"}", "a\nb\nc\nd\ne\nf\ng"):
            got, want = both("POST", "/api/jhd/parse", {"content": bad})
            self.assertEqual(got[0], want[0], bad)

    def test_sample_charts_as_a_new_account_gets_them(self):
        # the desktop app's charts folder starts with these, as a new web account's cloud does
        strip = lambda charts: [(n, re.sub(r'"saved_utc": "[^"]*"', "", v)) for n, v in charts]  # noqa: E731
        self.assertEqual(strip(engine.ENGINE.sample_charts()), strip(auth.sample_charts()))

    def test_houses_and_sunrise_are_the_pythons(self):
        # every bhava system and ayanamsa kind; sunrise under each definition, at the equator, mid latitudes and past the
        # polar circles (the midnight Sun and the polar night); the day or night of a moment, by sunrise and by 6 am LMT
        places = [(12.97, 77.59, 920.0), (51.48, 0.0, 0.0), (-33.87, 151.21, 20.0), (69.65, 18.96, 10.0), (-77.85, 166.67, 0.0)]
        dates = [(1990, 5, 17, 14.5, 5.5), (1869, 10, 2, 7.2, 4.65), (2026, 12, 21, 0.25, 1.0), (2026, 6, 21, 23.9, 2.0), (1600, 1, 1, 12.0, 0.0)]
        systems = [h for h in E.HOUSE_SYSTEM_CODES]
        keys = ["TRUE_LAHIRI", "PUSHYA_PAKSHA", "LAHIRI", "JAGANNATHA", "CHANDRA_HARI", "TROPICAL"]
        for (lat, lon, alt), (y, m, d, h, tz) in itertools.product(places, dates):
            birth = E.BirthData(y, m, d, h, tz, lon, lat, alt, True, "", 1005.0, 15.0)
            bj = json.dumps(dataclasses.asdict(birth))
            for key, var in itertools.product(keys, ({}, {"swisseph_202": True}, {"ephemeris": "xalen", "true_positions": False})):
                cfg = dataclasses.replace(E.EphemerisConfig(), ayanamsa=key, **var)
                cj = json.dumps(dataclasses.asdict(cfg))
                jd = birth.jd_ut
                for system in systems if key in ("TRUE_LAHIRI", "JAGANNATHA") else ["PLACIDUS"]:
                    try:
                        want = json.loads(json.dumps(E.house_cusps(jd, lat, lon, system, cfg)))
                    except Exception as e:   # Placidus and Koch past the polar circles: an error, the same one
                        with self.assertRaisesRegex(ValueError, "houses", msg=(key, system, lat, type(e))):
                            engine.ENGINE.house_cusps(jd, lat, lon, system, cj)
                        continue
                    self.assertEqual(json.loads(engine.ENGINE.house_cusps(jd, lat, lon, system, cj)), want, (key, var, system, lat, y))
            for definition, var in itertools.product(range(4), ({}, {"swisseph_202": True}, {"swisseph_202": True, "true_positions": False},
                                                                 {"ephemeris": "xalen", "swisseph_202": True})):
                cfg = dataclasses.replace(E.EphemerisConfig(), sunrise_definition=definition, **var)
                cj = json.dumps(dataclasses.asdict(cfg))
                try:
                    want = E.sunrise_sunset(birth, cfg)
                except E.EphemerisUnavailable:
                    continue
                self.assertEqual(json.loads(engine.ENGINE.sunrise_sunset(bj, cj)), want, (definition, var, lat, y))
                for lmt in (False, True):
                    self.assertEqual(json.loads(engine.ENGINE.day_night_span(bj, cj, lmt)), E.day_night_span(birth, cfg, lmt), (definition, var, lat, y, lmt))

    def test_the_chart_is_the_pythons(self):
        # /api/chart: positions, houses, sunrise, the special lagnas, upagrahas and sphutas, for every sample chart under
        # settings that reach each part
        variants = [{}, {"ayanamsa": "PUSHYA_PAKSHA", "swisseph_202": True, "nodes": "true"},
                    {"ayanamsa": "TROPICAL", "sidereal_nakshatras_in_tropical": True}, {"topocentric": True},
                    {"continuous_special_lagnas": True, "sunrise_definition": 2}, {"upagraha_day_definition": 1, "vyatipata_method": 1},
                    {"mandi_rise": 2, "gulika_rise": 1, "kaala_rise": 0, "gulika_in_saturn_portion": False, "mandi_in_saturn_portion": False},
                    {"ephemeris": "xalen", "true_positions": False}, {"ayanamsa": "JAGANNATHA", "no_nutation": True},
                    {"true_positions": False, "apparent_refraction": True}]
        names = json.loads(engine.ENGINE.handle("GET", "/api/samples", "", b"")[1])
        for name in names:
            jhd = json.loads(engine.ENGINE.handle("GET", "/api/samples/" + name, "", b"")[1])["content"]
            b = json.loads(engine.ENGINE.handle("POST", "/api/jhd/parse", "", json.dumps({"content": jhd}).encode())[1])["birth"]
            for settings in variants:
                got, want = both("POST", "/api/chart", {"birth": b, "settings": settings, "name": name})
                self.assertEqual(got, want, (name, settings))
        # a mode's moved bodies are still the Python's
        self.assertIsNone(engine.ENGINE.handle("POST", "/api/chart", "", json.dumps({"birth": {**b, "adjust": {"arc": 1.0}}}).encode()))

    def test_day_lords_and_panchanga_are_the_pythons(self):
        # every sample chart, before and after sunrise and noon, under each day definition and Kaala division
        names = json.loads(engine.ENGINE.handle("GET", "/api/samples", "", b"")[1])
        for name, hour in itertools.product(names, (None, 3.25, 11.9, 23.75)):
            jhd = json.loads(engine.ENGINE.handle("GET", "/api/samples/" + name, "", b"")[1])["content"]
            b = json.loads(engine.ENGINE.handle("POST", "/api/jhd/parse", "", json.dumps({"content": jhd}).encode())[1])["birth"]
            if hour is not None:
                b["hour_local"] = hour
            birth = E.BirthData(**b)
            for var in ({}, {"swisseph_202": True, "ayanamsa": "PUSHYA_PAKSHA", "nodes": "true"}, {"sunrise_definition": 2}):
                cfg = dataclasses.replace(E.EphemerisConfig(), **var)
                cj, bj = json.dumps(dataclasses.asdict(cfg)), json.dumps(dataclasses.asdict(birth))
                for sep, wd, md in itertools.product((True, False), (0, 1), (1, 2)):
                    self.assertEqual(json.loads(engine.ENGINE.day_lords(bj, cj, sep, wd, md)), E.day_lords(birth, cfg, sep, wd, md), (name, hour, var))
                self.assertEqual(json.loads(engine.ENGINE.panchanga(bj, cj)), E.panchanga(birth, E.build_chart(birth, cfg), cfg), (name, hour, var))

    def test_surya_siddhanta_is_left_to_the_python(self):
        cfg = dataclasses.replace(E.EphemerisConfig(), siddhanta=1)
        with self.assertRaisesRegex(ValueError, "not in the engine yet"):
            engine.ENGINE.planet_positions(2451545.0, json.dumps(dataclasses.asdict(cfg)))


if __name__ == "__main__":
    unittest.main()
