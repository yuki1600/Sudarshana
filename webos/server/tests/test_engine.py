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


def _engine_fixes():
    """The engine's changes after the port (CLAUDE.md: a ported route's change is made in the engine), laid over the Python
    for these checks so that it stays the reference: what each one fixed is what the patch adds.
    - The Muntha (tajika.muntha_position) was called without the period's start, so method 0 left it at the natal lagna,
      and without the lords' signs, so method 2 crashed past whole years: the start, and the natal chart's varga tables
      (the table the lagna's signs come from, as the reference program reads them).
    - A nakshatra dasa progression to a moment outside the dasa was a StopIteration (500): the form's error (422).
    - The Sun's arc of the progressions raised an arc past its mean motion for ever (a Sun already moved): the nearest turn.
    - Rising by the tip of the disc (the user's special lagna) divided by the distance, which the Surya Siddhanta model
      doesn't give (a ZeroDivisionError, 500): the model's own discs by the true motion, or the drik distance.
    - No moonrise or moonset (no calculation uses them): the civil day's panchanga computes neither, the Muhurta day and
      the Panchanga text show neither.
    - The Surya Siddhanta model past its polar circle was a math domain error, and its lagna's steps could swing between
      points for ever near it (the Python never returned): a place past 65.5 deg is reckoned at 65.5, and when 64 steps
      come no nearer, the point is found by bisection.
    - The Calendar in the Surya Siddhanta model asked for Uranus (a KeyError, 500): the model's nine grahas only.
    - The Surya Siddhanta's sunrise, its lagna's passage of the Sun, was searched in two-hour steps that miss it where a
      sign rises in seconds (sunrises a day or a month away, from about 62 deg): checked by an hourly scan, and found
      by bisection of the hour where the search missed."""
    import re
    from core_logic import dasa_systems as J, daily_panchanga as JP, miscellany as MS, tajika as T, time_search as TS, surya_siddhanta as SSM
    from core_logic.ephemeris import config as ECF, sunrise as SUN
    from server import miscellany as SM, modes, muhurta as MU, settings as ST, timeline as TL
    seen = {}
    real_muntha, real_period, real_jchart, real_fit, real_arc = T.muntha_position, T.tajaka_period, ST.jchart, modes.fit_dasa, J.nakshatra_progression_arc

    def period(*a, **kw):
        out = real_period(*a, **kw)
        seen["start"] = out[1]
        return out

    def jchart(*a, **kw):
        seen["natal"] = out = real_jchart(*a, **kw)
        return out

    def fit_dasa(d, event, natal, *a, **kw):
        counts = getattr(a[-1] if a else kw["ev"], "counts", None) or []
        start = float(counts[0]) if counts else 0.0
        for lvl, k in enumerate(counts[1:], 1):
            start += k * T.TAJAKA_LEVEL_YEARS[min(lvl, 5)]
        seen["natal"], seen["start"] = natal, start
        return real_fit(d, event, natal, *a, **kw)

    def muntha(ref_lon, ref_signs, counts, start_years=0.0, method=1, signs_of=None):
        natal = seen["natal"]
        return real_muntha(ref_lon, ref_signs, counts, seen["start"], method, signs_of=lambda p: [v[p] for v in natal.signs])

    def nakshatra_arc(mds, to_date, when, seed_lon, *a, **kw):
        if not any(p["start"] <= when <= p["end"] for p in mds):
            day = lambda d: "%04d-%02d-%02d" % (d.year, d.month, d.day)  # noqa: E731
            raise ValueError("the progression's moment is outside the dasa, which runs from %s to %s" % (day(mds[0]["start"]), day(mds[-1]["end"])))
        return real_arc(mds, to_date, when, seed_lon, *a, **kw)

    def sun_arc(natal_sun, sun_now, years, days):
        mean = days * 0.9856473590852141
        arc = (sun_now - natal_sun) + (years - 4) * 360.0
        while arc - mean < -30.0:
            arc += 360.0
        while arc - mean > 180.0:
            arc -= 360.0
        return arc

    def rise_set(jd, p, birth, sunrise_definition=0, backward=False, cfg=None):
        cfg = cfg or E.EphemerisConfig()
        place = E.planet_positions(jd, cfg)[TS.NAMES[p]]
        if cfg.siddhanta == 1 and sunrise_definition in (1, 2) and p < len(TS.RADIUS_KM):
            if cfg.sss_discs == 0:
                d = (0.0, 6500.0, 480.0, 30.0, 45.0, 52.5, 60.0, 37.5)[p]
                if p in (1, 2):
                    d = d * place["speed"] / (SSM._REVOLUTIONS[p] * 360.0 / 1577917828.0)
                if p == 1:
                    d = d * 324000.0 / 4331500.0
                sd = d / 1800.0
                sd = sd + 0.5666666666666667 if sunrise_definition == 2 else sd
            else:
                drik = dataclasses.replace(cfg, siddhanta=0, topocentric=False)
                sd = TS.semi_diameter(p, E.planet_positions(jd, drik)[TS.NAMES[p]]["dist"], sunrise_definition)
        else:
            sd = TS.semi_diameter(p, place["dist"], sunrise_definition)
        return (TS.longitude_event(jd, 0, -sd, p, "diff", backward, cfg, birth), TS.longitude_event(jd, 0, sd + 180.0, p, "diff", backward, cfg, birth))

    class NoMoonrise:
        """daily_panchanga's time_search, without the moonrise"""
        def __getattr__(self, name):
            return getattr(TS, name)

        @staticmethod
        def ecliptic_rise_set(*a, **kw):
            return 0.0, 0.0
    real_day, real_text = MU.day, SM.panchanga_day

    def muhurta_day(*a, **kw):
        out = real_day(*a, **kw)
        del out["moonrise"], out["moonset"]
        return out

    def panchanga_day(*a, **kw):
        out = real_text(*a, **kw)
        out["lines"][5] = re.sub(r", Moonrise at [^,]*, Moonset at [^,]*", "", out["lines"][5])
        return out

    real_ss_chart, real_year = SSM.chart, TL.year

    def ss_chart(jd_ut, longitude_east, latitude, *a, **kw):
        return real_ss_chart(jd_ut, longitude_east, max(-65.5, min(65.5, latitude)), *a, **kw)

    def bisection(latitude, ayanamsa, target, equatorial):
        def off(lon):
            return (SSM._rising_minutes(latitude, lon, ayanamsa, equatorial) - target + 720.0) % 1440.0 - 720.0
        lo = 0.0
        f_lo = off(lo)
        for k in range(1, 361):
            hi = float(k)
            f_hi = off(hi)
            if f_lo <= 0.0 and f_hi > 0.0 and f_hi - f_lo < 720.0:
                a, b = lo, hi
                for _ in range(200):
                    mid = (a + b) * 0.5
                    f = off(mid)
                    if abs(f) * 0.25 <= 2.0833333333333335e-4:
                        return mid
                    a, b = (mid, b) if f <= 0.0 else (a, mid)
                return (a + b) * 0.5
            lo, f_lo = hi, f_hi
        raise ValueError("the Surya Siddhanta's lagna does not settle")

    def horizon_point(latitude, sun_now, sun_rise, ayanamsa, minutes, equatorial):
        target = SSM._rising_minutes(latitude, sun_rise, ayanamsa, equatorial) + minutes
        guess = SSM.norm360(minutes * 0.25 + sun_rise)
        r = SSM._rising_minutes(latitude, guess, ayanamsa, equatorial)
        n, best, stale = 0, float("inf"), 0
        while True:
            off = SSM._angdist(r * 0.25, target * 0.25)
            if off <= 2.0833333333333335e-4:
                break
            best, stale = (off, 0) if off < best else (best, stale + 1)
            if stale > 64 or n > 100_000:
                guess = bisection(latitude, ayanamsa, target, equatorial)
                break
            guess = SSM.norm360((target - r) * 0.25 + guess)
            r = SSM._rising_minutes(latitude, guess, ayanamsa, equatorial)
            n += 1
        return SSM.norm360(guess) + sun_now - sun_rise

    def sss_crossing(f, target, found, frm, direction):
        prev_t, prev_f = frm, f(frm, target)
        for k in range(1, 49):
            t = frm + direction * k / 24.0
            ft = f(t, target)
            a, b, fa, fb = (prev_t, t, prev_f, ft) if direction > 0.0 else (t, prev_t, ft, prev_f)
            if fb < fa:
                if found is not None and a - 1.0 / 1440.0 <= found <= b + 1.0 / 1440.0:
                    return found
                for _ in range(64):
                    mid = (a + b) * 0.5
                    if mid <= a or mid >= b:
                        break
                    a, b = (mid, b) if f(mid, target) >= fa else (a, mid)
                return (a + b) * 0.5
            prev_t, prev_f = t, ft
        if found is None:
            raise ValueError("no crossing found")
        return found

    sunrises = {}

    def sss_sunrise_sunset(birth, cfg):
        # one day's at one place under one setting, kept: the Python's model makes each of the scan's charts slowly
        key = (dataclasses.astuple(birth), dataclasses.astuple(cfg))
        if key not in sunrises:
            sunrises[key] = sss_day(birth, cfg)
        return dict(sunrises[key])

    def sss_day(birth, cfg):
        dep = SUN._SSS_DEPRESSION.get(cfg.sunrise_definition, 0.834765345044413)
        midnight = E.julian_day_ut(birth.year, birth.month, birth.day, 0.0 - birth.tz_east_hours, birth.gregorian)

        def f(t, target):
            c = ECF._sss_chart(t, cfg, birth.longitude_east, birth.latitude)
            return (c["lagna"] - c["positions"]["Sun"][0] - target) % 360.0

        def search(*a):
            try:
                return TS.longitude_event(*a)
            except ValueError:
                return None
        rise = sss_crossing(f, -dep, search(midnight + 1.0, 0, -dep, 1, "diff", True, cfg, birth), midnight + 1.0, -1.0)
        sset = sss_crossing(f, 180.0 + dep, search(rise, 0, 180.0 + dep, 1, "diff", False, cfg, birth), rise, 1.0)
        return {"sunrise_hours": (rise - midnight) * 24.0, "sunset_hours": (sset - midnight) * 24.0, "sunrise_jd": rise, "sunset_jd": sset}

    def calendar_year(birth, cfg, y, *a, **kw):
        if cfg.siddhanta != 1:
            return real_year(birth, cfg, y, *a, **kw)
        with mock.patch.object(TL, "BODIES", [b for b in TL.BODIES if b not in ("Uranus", "Neptune", "Pluto")]):
            return real_year(birth, cfg, y, *a, **kw)

    return [mock.patch.object(SUN, "_sss_sunrise_sunset", sss_sunrise_sunset), mock.patch.object(SSM, "chart", ss_chart), mock.patch.object(SSM, "_horizon_point", horizon_point), mock.patch.object(TL, "year", calendar_year),
            mock.patch.object(TS, "ecliptic_rise_set", rise_set), mock.patch.object(JP, "S", NoMoonrise()), mock.patch.object(MU, "day", muhurta_day),
            mock.patch.object(SM, "panchanga_day", panchanga_day), mock.patch.object(T, "muntha_position", muntha), mock.patch.object(T, "tajaka_period", period), mock.patch.object(ST, "jchart", jchart),
            mock.patch.object(modes, "fit_dasa", fit_dasa), mock.patch.object(J, "nakshatra_progression_arc", nakshatra_arc),
            mock.patch.object(MS, "progression_sun_arc", sun_arc)]


_FIXES = _engine_fixes()


def setUpModule():
    for p in _FIXES:
        p.start()


def tearDownModule():
    for p in _FIXES:
        p.stop()


def client(raise_server_exceptions=True):
    return TestClient(app, base_url="http://127.0.0.1:8000", raise_server_exceptions=raise_server_exceptions)


def both(method: str, path: str, body=None, query: str = "", crash_ok=False):
    """The same request answered by the engine and by the Python route (the engine switched off): (status, JSON) each.
    ``path`` decoded, as the server hands it on. ``crash_ok``: an exception in the Python route is its 500 (plain text)
    rather than the test's error."""
    raw = b"" if body is None else json.dumps(body).encode()
    out = engine.ENGINE.handle(method, path, query, raw)
    assert out is not None, "the engine declined %s %s" % (method, path)
    with mock.patch.object(engine, "ON", False):
        url = urllib.parse.quote(path) + ("?" + query if query else "")
        r = client(not crash_ok).request(method, url, content=raw, headers={"content-type": "application/json"})
    return (out[0], json.loads(out[1])), (r.status_code, r.json() if r.headers.get("content-type", "").startswith("application/json") else r.text)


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

    def test_big_answers_are_gzipped_once(self):
        # a database's megabytes: gzipped for a client that takes it and kept (the same bytes the second time), plain for
        # one that doesn't; a small answer is the gzip middleware's as before
        c = client()
        a = c.get("/api/mundane/data/disasters", headers={"accept-encoding": "gzip"})
        self.assertEqual((a.status_code, a.headers.get("content-encoding"), a.headers.get("vary")), (200, "gzip", "Accept-Encoding"))
        self.assertIn("content-security-policy", a.headers)
        n = len(engine._GZIPPED)
        b = c.get("/api/mundane/data/disasters", headers={"accept-encoding": "gzip"})
        self.assertEqual((b.json(), len(engine._GZIPPED)), (a.json(), n))
        plain = c.get("/api/mundane/data/disasters", headers={"accept-encoding": "identity"})
        self.assertIsNone(plain.headers.get("content-encoding"))
        self.assertEqual(plain.json(), a.json())
        self.assertNotEqual(c.get("/api/settings/schema", headers={"accept-encoding": "gzip"}).headers.get("vary"), None)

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
        # a mode's moved bodies: TestModeCharts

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

    def test_panels_are_the_pythons(self):
        # /api/panel: every view, every division, bhava charts from several references and house types, custom and sub
        # vargas, the arudha options, and a transit's bhava chart placed in the natal houses
        from core_logic import varga_charts as V
        names = json.loads(engine.ENGINE.handle("GET", "/api/samples", "", b"")[1])
        births = []
        for name in names:
            jhd = json.loads(engine.ENGINE.handle("GET", "/api/samples/" + name, "", b"")[1])["content"]
            births.append(json.loads(engine.ENGINE.handle("POST", "/api/jhd/parse", "", json.dumps({"content": jhd}).encode())[1])["birth"])
        views = ["standard", "with_graha_arudhas", "upagraha", "graha_arudha", "dual_graha_arudha", "chandra_arudha", "surya_arudha",
                 "varnada", "chara_karaka", "special_lagna"]
        specs = [{"kind": "varga", "d": d} for d in V.DIVISIONS] + [{"kind": "bhava", "d": d} for d in (1, 9, 10)] + [
            {"kind": "custom", "d": 13, "cyclic": c, "from_sign": f, "reverse_even": r, "start": st} for c, f, r, st in ((False, True, True, 6), (True, False, False, 0))] + [
            {"kind": "sub", "m": 9, "n": 3}, {"kind": "sub", "m": 12, "n": 1}]
        variants = [{}, {"bhava_ref": 0, "house_type": 3}, {"bhava_ref": 0, "house_type": 4, "house_cusp_in_middle": False}, {"bhava_ref": 8, "bhava_nodes_reversed": True},
                    {"bhava_ref": 2, "house_type_graha": 2}, {"arudha_longitude": True, "arudha_base": 10}, {"arudha_longitude": True, "arudha_div_longs": True, "arudha_base": 8},
                    {"chara_karakas": 3, "arudha_exceptions_graha": False, "arudha_nodes": False}, {"chara_karakas": 2}, {"d9": 1, "d2": 0, "d10": 4}]
        for i, b in enumerate(births):
            for j, settings in enumerate(variants):
                for k, spec in enumerate(specs):
                    if (i + j + k) % 3:
                        continue   # a third of the grid, each view and division still met many times
                    view = views[(i + j + k) % len(views)]
                    optional = [None, {"outer": True}, {"nodes": False, "arudhas": False, "md": False}][(i + k) % 3]
                    req = {"birth": b, "spec": spec, "view": view, "optional": optional, "settings": settings}
                    if spec["kind"] == "bhava" and k % 2:
                        req["natal"] = births[(i + 1) % len(births)]
                    got, want = both("POST", "/api/panel", req)
                    self.assertEqual(got, want, (i, settings, spec, view, optional))
        for bad in ({"kind": "varga", "d": 13}, {"kind": "sub", "m": 9, "n": 13}, {"kind": "custom", "d": 4000}):
            got, want = both("POST", "/api/panel", {"birth": births[0], "spec": bad})
            self.assertEqual((got[0], want[0]), (422, 422), bad)

    def test_key_info_is_the_pythons(self):
        from core_logic import varga_charts as V
        variants = [{}, {"chara_karakas": 3, "arudha_exceptions_bhava": False}, {"chara_karakas": 2, "arudha_nodes": False},
                    {"uranus_exalted": 2, "neptune_own": -1, "pluto_exalted": -1}, {"ayanamsa": "TROPICAL", "sidereal_nakshatras_in_tropical": True},
                    {"d9": 3, "mirror_reversed_longitudes": False, "chara_karakas": 1}]
        for i, b in enumerate(self.births()):
            for j, settings in enumerate(variants):
                for k, d in enumerate(V.DIVISIONS):
                    if (i + j + k) % 2:
                        continue
                    got, want = both("POST", "/api/key_info", {"birth": b, "settings": settings, "name": "x", "division": d})
                    self.assertEqual(got, want, (i, settings, d))
        got, want = both("POST", "/api/key_info", {"birth": self.births()[0], "division": 13})
        self.assertEqual((got[0], want[0]), (422, 422))

    def test_ashtakavarga_is_the_pythons(self):
        from core_logic import varga_charts as V
        variants = [{}, {"av_definition": 0}, {"av_bhava_driven_sav": True}, {"av_parasara_0": False, "av_parasara_3": False, "av_parasara_5": False}]
        for i, b in enumerate(self.births()):
            for j, settings in enumerate(variants):
                for k, d in enumerate(V.DIVISIONS):
                    if (i + j + k) % 3:
                        continue
                    lagna = None if k % 2 else (i + k) % 12
                    got, want = both("POST", "/api/ashtakavarga", {"birth": b, "settings": settings, "division": d, "lagna": lagna})
                    self.assertEqual(got, want, (i, settings, d, lagna))

    @staticmethod
    def births(_self=None):
        if not hasattr(TestEngine, "_births"):
            out = []
            for name in json.loads(engine.ENGINE.handle("GET", "/api/samples", "", b"")[1]):
                jhd = json.loads(engine.ENGINE.handle("GET", "/api/samples/" + name, "", b"")[1])["content"]
                out.append(json.loads(engine.ENGINE.handle("POST", "/api/jhd/parse", "", json.dumps({"content": jhd}).encode())[1])["birth"])
            TestEngine._births = out
        return TestEngine._births

    def test_surya_siddhanta_model(self):
        # the Surya Siddhanta model's positions (speeds by a day's difference, its own retrogression) and the SSS
        # ayanamsa, at moments over five millennia, at places from the equator to past the tropics and at Ujjain (no
        # place), under its own ayanamsa and the chosen ones; past the polar circles reckoned at 65.5 deg (_engine_fixes)
        import random
        rnd = random.Random(19)
        kinds = ["SSS", "TRUE_LAHIRI", "LAHIRI", "JAGANNATHA", "CHANDRA_HARI", "TROPICAL", "PUSHYA_PAKSHA", "DEVA_DATTA"]
        for i in range(32):
            jd = rnd.uniform(1_000_000.0, 2_700_000.0)
            cfg = dataclasses.replace(E.EphemerisConfig(), siddhanta=1, ayanamsa=kinds[i % len(kinds)], ayanamsa_offset_deg=rnd.choice([0.0, 0.25]),
                                      swisseph_202=rnd.random() < .2)
            b = None if i % 4 == 0 else E.BirthData(2000, 1, 1, 12.0, 0.0, rnd.uniform(-180, 180), rnd.uniform(-60, 60))
            want = json.loads(json.dumps(E.planet_positions(jd, cfg, b)))
            got = json.loads(engine.ENGINE.planet_positions(jd, json.dumps(dataclasses.asdict(cfg)), json.dumps(dataclasses.asdict(b)) if b else None, False))
            self.assertEqual(got, want, (jd, cfg.ayanamsa, b))
            sss = dataclasses.replace(cfg, siddhanta=rnd.randrange(2), ayanamsa="SSS")
            lon = None if b is None else b.longitude_east
            self.assertEqual(engine.ENGINE.ayanamsa_value(jd, json.dumps(dataclasses.asdict(sss)), lon), E.ayanamsa_value(jd, sss, lon))
        polar = E.BirthData(2000, 6, 21, 12.0, 1.0, 18.0, 78.0)
        cfg = dataclasses.replace(E.EphemerisConfig(), siddhanta=1)
        want = json.loads(json.dumps(E.house_cusps(polar.jd_ut, polar.latitude, polar.longitude_east, "PORPHYRY", cfg)))
        got = json.loads(engine.ENGINE.house_cusps(polar.jd_ut, polar.latitude, polar.longitude_east, "PORPHYRY", json.dumps(dataclasses.asdict(cfg))))
        self.assertEqual(got, want)
        at_limit = json.loads(engine.ENGINE.house_cusps(polar.jd_ut, 65.5, polar.longitude_east, "PORPHYRY", json.dumps(dataclasses.asdict(cfg))))
        self.assertEqual(got, at_limit)
        self.assertEqual(*both("POST", "/api/chart", {"birth": dataclasses.asdict(polar), "settings": {"siddhanta": 1}}))


def call(name, *args):
    return json.loads(engine.ENGINE.call(name, json.dumps(args)))


def longitudes(n=400, seed=7):
    """Boundary-heavy longitudes: every part edge of the common divisions, a hair either side, and random ones."""
    import random
    rnd = random.Random(seed)
    edges = sorted({round(k * 30.0 / d, 9) for d in (2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144, 150) for k in range(d)})
    xs = [s * 30.0 + e + eps for s in (0, 1, 4, 7, 10, 11) for e in edges[::7] for eps in (0.0, 1e-9, -1e-9) if 0 <= s * 30.0 + e + eps < 360]
    return xs + [rnd.uniform(0, 360) for _ in range(n)] + [0.0, 359.9999999999, 29.999999999999996, 30.0]


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestPortedFunctions(unittest.TestCase):
    """Each ported function beside the Python it ports, on many inputs: the same answers to the last bit."""

    def test_varga_charts(self):
        from core_logic import varga_charts as V
        opts = [V.VargaOptions(), V.VargaOptions(equal_d30_longitudes=False, mirror_reversed_longitudes=False, d150=0, ardha_nadi_ruler=0)]
        for n, schemes in V.SCHEMES.items():   # every scheme of every division, one at a time
            for k in range(len(schemes)):
                opts.append(V.VargaOptions(**{"d%d" % n: k}, ardha_nadi_ruler=k % 3))
        for o, lon in itertools.product(opts, longitudes(60)[::5]):
            od = dataclasses.asdict(o)
            for d in V.DIVISIONS:
                self.assertEqual(call("varga_sign", lon, d, od), V.varga_sign(lon, d, o), (lon, d, od))
                self.assertEqual(call("varga_longitude", lon, d, od), V.varga_longitude(lon, d, o), (lon, d, od))
            self.assertEqual(call("d150", lon, od), list(V.d150(lon, o)), (lon, od))
            self.assertEqual(call("sub_varga", lon, 9, 3, od), V.sub_varga(lon, 9, 3, o))
            self.assertEqual(call("sub_varga", lon, 12, 1, od), V.sub_varga(lon, 12, 1, o))
        for lon in longitudes(200):
            for varga in range(26):
                for names in (0, 1):
                    self.assertEqual(call("amsa_ruler", lon, varga, {}, names), list(V.amsa_ruler(lon, varga, V.DEFAULT, names)), (lon, varga))
            for n, cyc, fs, rev, start in itertools.product((7, 13, 150), (False, True), (False, True), (False, True), range(10)):
                self.assertEqual(call("custom_varga", lon, n, cyc, fs, rev, start), V.custom_varga(lon, n, cyc, fs, rev, start))
            for ref, node, mid, rev in itertools.product((3.0, 14.99, 15.0, 27.5), (False, True), (False, True), (False, True)):
                self.assertEqual(call("bhava_chart_sign", lon, ref, node, mid, rev), V.bhava_chart_sign(lon, ref, node, mid, rev))
            self.assertEqual(call("d30_unequal_longitude", lon % 30, True), V.d30_unequal_longitude(lon % 30, True))

    def test_natal_chart(self):
        from core_logic import natal_chart as N, utils as U
        fns = {1: N.compute_varga_d1, 3: N.compute_varga_d3, 4: N.compute_varga_d4, 5: N.compute_varga_d5, 6: N.compute_varga_d6,
               7: N.compute_varga_d7, 8: N.compute_varga_d8, 9: N.compute_varga_d9, 10: N.compute_varga_d10, 11: N.compute_varga_d11,
               12: N.compute_varga_d12, 16: N.compute_varga_d16, 20: N.compute_varga_d20, 24: N.compute_varga_d24, 27: N.compute_varga_d27,
               30: N.compute_varga_d30, 40: N.compute_varga_d40, 45: N.compute_varga_d45, 60: N.compute_varga_d60, 81: N.compute_varga_d81,
               144: N.compute_varga_d144}
        for lon in longitudes(300):
            for n, fn in fns.items():
                self.assertEqual(call("natal_varga", lon, n, False), fn(lon), (lon, n))
            for us in (False, True):
                self.assertEqual(call("natal_varga", lon, 2, us), N.compute_varga_d2(lon, "us" if us else "parasara"))
                self.assertEqual(call("natal_varga", lon, 3, us), N.compute_varga_d3(lon, "somnath" if us else "parasara"))
                self.assertEqual(call("natal_varga", lon, 108, us), N.compute_varga_d108(lon, 1 if us else 0))
            for p in N.EXALTATION:
                self.assertEqual(call("graha_dignity", p, lon), N.get_graha_dignity(p, lon), (p, lon))
            info = N.get_nakshatra_info(lon)
            self.assertEqual(call("nakshatra_info", lon), [info["nakshatra_idx"], info["pada"], info["deg_in_nak"]])
            self.assertEqual(call("split_sign_dms", lon), list(U.split_sign_dms(lon)))
            self.assertEqual(call("deg_to_dms", lon), list(U.deg_to_dms(lon)))
            for row in N._MB_ROWS:
                for sar, loc in itertools.product((False, True), (0, 1, 2)):
                    self.assertEqual(call("mrityu_bhaga_distance", row, lon, sar, loc), list(N.mrityu_bhaga_distance(row, lon, sar, loc)))
            for raman in (False, True):
                self.assertEqual(call("pushkara_position", lon, raman), list(N.pushkara_position(lon, raman)))
            for m in ("parasara", "parivritti", "somanatha", "jagannatha", "uma_shambhu"):
                self.assertEqual(call("drekkana", lon, m), list(N.compute_drekkana(lon, m)))

    def test_charts_of_karakas_war_combustion_and_strength(self):
        import random
        from core_logic import natal_chart as N, sign_strength as SS
        rnd = random.Random(11)
        try:
            for case in range(400):
                lons = [rnd.uniform(0, 360) for _ in range(10)]
                if case % 3 == 0:   # close degrees, so the ties and the shared-degree rules come up
                    base = rnd.uniform(0, 29)
                    lons = [rnd.randrange(12) * 30 + base + rnd.choice((0.0, 0.3, 0.7)) for _ in range(10)]
                if case % 5 == 0:   # crowded signs
                    lons = [rnd.choice((0, 30, 210, 300)) + rnd.uniform(0, 30) for _ in range(10)]
                lons[9] = (lons[8] + 180.0) % 360.0
                signs = [int(x // 30) for x in lons]
                retro = [rnd.random() < 0.3 for _ in range(10)]
                for d in range(4):
                    self.assertEqual(call("chara_karaka_slots", lons, signs, d), N.chara_karaka_slots(lons, signs, d), (lons, d))
                self.assertEqual(call("planetary_war", lons), [list(N.planetary_war(lons)[p]) for p in range(1, 10)])
                for p, motion, classical in itertools.product(range(1, 10), (False, True), (False, True)):
                    self.assertEqual(call("is_combust", p, lons, retro, motion, classical), N.is_combust(p, lons, retro, motion, classical))
                for nodal in (False, True):
                    SS.set_nodal_exaltation(nodal)
                    typed = None if case % 4 else {"aq": rnd.choice((None, 7, 8)), "sc": rnd.choice((None, 3, 9)), "start": rnd.randrange(12),
                                                   "start_exception": rnd.choice((None, 0, 1, 2)),
                                                   "stronger": [rnd.choice((None, 0, 1)) for _ in range(6)], "exception": [rnd.choice((None, 0, 1, 2)) for _ in range(6)]}
                    ss = lambda name, *args: call("ss." + name, *args, nodal, typed)  # noqa: E731
                    with SS.typed_strengths(typed):
                        for a in range(12):
                            for b_ in range(12):
                                self.assertEqual(ss("rasi_drishti", a, b_, signs, lons), SS.rasi_drishti(a, b_))
                            for rule in "AB":
                                self.assertEqual(ss("stronger_sign", a, (a + 6) % 12, signs, lons, rule), SS.stronger_sign(a, (a + 6) % 12, signs, lons, rule), (a, rule))
                            self.assertEqual(ss("sign_lord", a, None, signs, lons), SS.sign_lord(a, signs, lons))
                            self.assertEqual(ss("dasa_sign_lord", a, None, signs, lons), SS.dasa_sign_lord(a, signs))
                            self.assertEqual(ss("stronger_of_7th", a, None, signs, lons), SS.stronger_of_7th(a, signs, lons))
                            self.assertEqual(ss("direction_override", a, None, signs, lons), SS.direction_override(a, signs, lons))
                            self.assertEqual(ss("planets_in_sign", a, None, signs, lons), SS.planets_in_sign(a, signs, lons))
                        for pair in ((7, 8), (3, 9)):
                            self.assertEqual(ss("stronger_co_lord", *pair, signs, lons), SS.stronger_co_lord(*pair, signs, lons))
                            self.assertEqual(ss("stronger_co_lord_dasa", *pair, signs, lons), SS.stronger_co_lord_dasa(*pair, signs))
                        for p, q in ((7, 9), (1, 6), (2, 3), (4, 5)):
                            self.assertEqual(ss("stronger_by_dignity", p, q, signs, lons), SS.stronger_by_dignity(p, q, signs, lons))
                            self.assertEqual(ss("stronger_for_sthira", p, q, signs, lons), SS.stronger_for_sthira(p, q, signs, lons))
                        for p, exc in itertools.product(range(1, 10), (False, True)):
                            self.assertEqual(ss("graha_arudha", p, exc, signs, lons), SS.graha_arudha(p, signs, lons, exc))
                        for exc, nodes in itertools.product((False, True), (False, True)):
                            self.assertEqual(ss("bhava_arudhas", exc, nodes, signs, lons), SS.bhava_arudhas(signs, lons, exc, nodes))
                        self.assertEqual(ss("sort_signs", list(range(12)), "B", signs, lons), SS.sort_signs(range(12), signs, lons, "B"))
                        table = [rnd.uniform(0, 360) for _ in range(12)]
                        for exc, rev in itertools.product((False, True), (False, True)):
                            self.assertEqual(ss("longitude_bhava_arudhas", lons[0], table, signs, lons, exc, rev),
                                             SS.longitude_bhava_arudhas(lons[0], lambda g: table[g], exc, rev))
        finally:
            SS.set_nodal_exaltation(settings.SettingsIn().nodal_parasara)


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestStrengths(unittest.TestCase):
    """Shadbala, vimsopaka, vaiseshikamsa, the avasthas and the relationships beside the Python."""

    def test_shadbala_of_every_sample_chart(self):
        from core_logic import shadbala as SB
        for b in TestEngine.births(TestEngine()):
            birth = E.BirthData(**b)
            for var, mt in itertools.product(({}, {"ayanamsa": "PUSHYA_PAKSHA", "nodes": "true", "swisseph_202": True}, {"sunrise_definition": 2}), (False, True)):
                cfg = dataclasses.replace(E.EphemerisConfig(), **var)
                SB.set_moolatrikona_bphs(mt)
                try:
                    sb = E.chart_shadbala(birth, E.build_chart(birth, cfg), cfg)
                    want = json.loads(json.dumps({**sb, "rashmis": SB.rashmis_ishta_kashta(sb["planets"])}))
                finally:
                    SB.set_moolatrikona_bphs(settings.SettingsIn().moolatrikona_bphs)
                self.assertEqual(call("chart_shadbala", b, dataclasses.asdict(cfg), mt), want, (b["place"], var, mt))

    def test_vargas_strengths_and_avasthas(self):
        import random
        from core_logic import avasthas as AV, aspects_friendships as AF, shadbala as SB, sign_strength as SS
        rnd = random.Random(5)
        names = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
        try:
            for case in range(300):
                lons = [rnd.uniform(0, 360) for _ in range(9)]
                lons[8] = (lons[7] + 180.0) % 360.0
                if case % 4 == 0:
                    lons[3] = (lons[0] + rnd.uniform(-20, 20)) % 360.0   # Mercury and Venus near the Sun, for combustion and war
                    lons[5] = (lons[0] + rnd.uniform(-9, 9)) % 360.0
                lagna = rnd.uniform(0, 360)
                vs = [[rnd.randrange(12) for _ in range(9)] for _ in range(20)]
                vs[0] = [int(x // 30) for x in lons]
                nodal = case % 2 == 0
                SS.set_nodal_exaltation(nodal)
                self.assertEqual(call("compound_relationships", vs[3]), SB.compound_relationships(vs[3]))
                for rasi in (False, True):
                    got = call("vimsopaka_balas", vs, rasi)
                    want = SB.vimsopaka_balas(dict(zip(SB.VARGA_ORDER, vs)), rasi)
                    self.assertEqual(got, [[want[n][g] for g in ("dasa", "shodasa", "sapta", "shad")] for n in names])
                for mode in range(8):
                    flags = {k: rnd.random() < 0.5 for k in ("past_table", "combustion", "dispositor_combustion", "combustion_classical", "defeat", "dispositor_defeat",
                                                              "neecha", "dispositor_neecha", "dispositor_neecha_rasi", "poor_vimsopaka", "dispositor_poor_vimsopaka",
                                                              "sayanadi", "dispositor_sayanadi")}
                    amsa = dict(swarudha=mode, rasi_lons=lons, retrograde=[rnd.random() < 0.3 for _ in range(9)],
                                lagna_signs=[rnd.randrange(12) for _ in range(20)], lagna_lon=lagna, ghatis_since_sunrise=rnd.uniform(0, 60), **flags)
                    want = SB.vaiseshikamsa_counts(dict(zip(SB.VARGA_ORDER, vs)), SB.AmsaBala(**amsa) if mode else None)
                    got = call("vaiseshikamsa_counts", vs, amsa if mode else None, nodal)
                    self.assertEqual(got, [[want[n][g] for g in ("shad", "sapta", "dasa", "shodasa")] for n in names], mode)
                for compound, varga, burnt in itertools.product((False, True), (False, True), (False, True)):
                    v = vs[1] if varga else None
                    cb = [rnd.random() < 0.3 for _ in range(9)] if burnt else None
                    want = json.loads(json.dumps(AV.graha_avasthas(lons, lagna, case % 60 + 0.37, compound, v, cb)))
                    self.assertEqual(call("graha_avasthas", lons, lagna, case % 60 + 0.37, compound, v, cb, nodal), want)
                for d in (0.0, 29.99, 45.0, 90.0, 120.0, 175.0, 180.0, 205.0, 239.0, 260.0, 299.9, rnd.uniform(0, 360)):
                    for planet, full in itertools.product(range(1, 8), (False, True)):
                        self.assertEqual(call("aspect_value", d, planet, full), SB.aspect_value(d, planet, full), (d, planet, full))
                    for p in names:
                        self.assertEqual(call("drik_virupas", d, p, 100.0), AF.compute_parasara_drik_virupas(d, p, 100.0))
                for p, q in itertools.product(names, names):
                    self.assertEqual(call("natural_relationship", p, q), AF.get_natural_relationship(p, q))
                    m = AF.compute_panchadha_maitri(p, q, vs[0][0], vs[0][4])
                    self.assertEqual(call("panchadha_maitri", p, q, vs[0][0], vs[0][4]), [m["compound_score"], m["compound_name_en"], m["compound_name_sa"]])
                conj = rnd.sample(names, 3)
                asp = rnd.sample(names, 2)
                for dig in ("Exalted", "Own Sign", "Enemy sign", "Friend", "Moolatrikona", "General Sign"):
                    laj = AV.compute_lajjitadi_avastha("Moon", case % 12, case % 12 + 1, conj, asp, dig)
                    self.assertEqual(call("lajjitadi", case % 12, case % 12 + 1, conj, asp, dig),
                                     [laj["primary_lajjitadi_avastha"], laj["meaning"], laj["all_qualifying_states"]])
        finally:
            SS.set_nodal_exaltation(settings.SettingsIn().nodal_parasara)


def random_births(n, seed):
    """Births across the years and the globe, at any time of day, for checks the sample charts alone don't reach."""
    import random
    rnd = random.Random(seed)
    out = []
    for _ in range(n):
        y = rnd.randint(1800, 2100)
        out.append({"year": y, "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "hour_local": round(rnd.uniform(0, 24), 4),
                    "tz_east_hours": rnd.choice([-8.0, -5.0, 0.0, 1.0, 5.5, 9.0, 10.0]), "longitude_east": round(rnd.uniform(-180, 180), 3),
                    "latitude": round(rnd.uniform(-60, 65), 3), "place": "Somewhere"})
    return out


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestStrengthRoutes(unittest.TestCase):
    """The Strengths tab's routes beside the Python, in the settings that change them."""

    VARIANTS = [{}, {"d2": 0, "d3": 2, "d9": 1, "d10": 3, "d30": 1},
                {"swarudha": 3, "amsa_combustion": True, "amsa_neecha": True, "amsa_defeat": True},
                {"swarudha": 7, "amsa_dispositor_sayanadi": True, "amsa_poor_vimsopaka": True, "vimsopaka_from_rasi": True},
                {"nodal_parasara": False, "moolatrikona_bphs": False, "weekday_definition": 1, "mahakala_definition": 2,
                 "kaala_day_night_separate": False, "combustion_classical": False},
                {"house_type": 0, "house_cusp_in_middle": False, "av_definition": 0, "av_bhava_driven_sav": True, "swarudha": 1},
                {"ayanamsa": "RAMAN", "nodes": "mean", "sunrise_definition": 2, "house_type": 5}]

    def test_strengths(self):
        for i, b in enumerate(TestEngine.births()):
            for j, s in enumerate(self.VARIANTS):
                if (i + j) % 2:
                    continue
                got, want = both("POST", "/api/strengths", {"birth": b, "settings": s})
                self.assertEqual(got, want, (i, s))

    def test_strengths_and_yogas_of_many_charts(self):
        for i, b in enumerate(random_births(70, 17)):
            got, want = both("POST", "/api/strengths", {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)]})
            self.assertEqual(got, want, (i, b))

    def test_yogas_of_many_charts(self):
        import random
        from core_logic import house_systems as H, sign_strength as SS, yoga_engine as Y
        names = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
        rnd = random.Random(23)
        seen = set()
        try:
            for case in range(3000):
                if case % 2:
                    lons = [rnd.uniform(0, 360) for _ in range(10)]
                else:   # the grahas in a few signs, for the Naabhasa and the conjunctions
                    bases = [rnd.randrange(12) for _ in range(rnd.randint(1, 4))]
                    lons = [(rnd.choice(bases) * 30 + rnd.uniform(0, 30)) % 360 for _ in range(10)]
                lons[9] = (lons[8] + 180.0) % 360.0
                hora, ghati = rnd.uniform(0, 360), rnd.uniform(0, 360)
                group, varga = case % 11, (0 if case % 3 else rnd.randrange(23))
                bhavas = H.bhava_spans(lons[0], case % 3, [lons[0] + 30.0 * i for i in range(12)], bool(case % 2)) if case % 4 == 0 else None
                middle, nodal = case % 5 != 0, case % 7 != 0
                SS.set_nodal_exaltation(nodal)
                chart = {"planet_longitudes": dict(zip(names, lons[1:])), "lagna_lon": lons[0],
                         "special_lagnas": {"Hora_Lagna": hora, "Ghati_Lagna": ghati}}
                want = json.loads(json.dumps(Y.chart_yogas(chart, group, varga, bhavas, middle)))
                got = call("chart_yogas", lons, hora, ghati, group, varga, bhavas, middle, nodal)
                self.assertEqual(got, want, case)
                seen |= {(r["group"], r["index"]) for r in want}
        finally:
            SS.set_nodal_exaltation(settings.SettingsIn().nodal_parasara)
        catalogue = sum(len(g) for g in Y.CATALOGUE)
        self.assertGreater(len(seen), catalogue * 0.8, "only %d of %d yogas reached" % (len(seen), catalogue))

    def test_aspect_table(self):
        from core_logic import varga_charts as V
        extra = [{"aspect_full": 60, "aspect_parasara": False}, {"bhava_nodes_reversed": True, "combustion_by_motion": False}]
        births = TestEngine.births() + random_births(30, 29)
        for i, b in enumerate(births):
            for j, s in enumerate(self.VARIANTS + extra):
                if (i + j) % 3:
                    continue
                d, ref = (1 if (i + j) % 2 else V.DIVISIONS[(i * 5 + j) % 23]), (0 if (i + j) % 4 < 2 else (i + j) % 10)
                got, want = both("POST", "/api/aspect_table", {"birth": b, "settings": s, "division": d, "ref": ref})
                self.assertEqual(got, want, (i, s, d, ref))
        for bad in ({"ref": 10}, {"division": 13}):
            (es, _), (ps, _) = both("POST", "/api/aspect_table", {"birth": births[0], **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_yogas(self):
        from core_logic import varga_charts as V
        got, want = both("GET", "/api/yogas/list")
        self.assertEqual(got, want)
        births = TestEngine.births() + random_births(20, 31)
        for i, b in enumerate(births):
            for j, s in enumerate(self.VARIANTS):
                if (i + j) % 3:
                    continue
                d = 1 if (i + j) % 2 else V.DIVISIONS[(i * 3 + j) % 23]
                body = {"birth": b, "settings": s, "group": (i + j) % 11, "division": d, "bhava": (i + j) % 4 < 2}
                got, want = both("POST", "/api/yogas", body)
                self.assertEqual(got, want, body)
        for bad in ({"group": 11}, {"division": 13}, {"bhava": "maybe"}):
            (es, _), (ps, _) = both("POST", "/api/yogas", {"birth": births[0], **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_bars(self):
        from core_logic import varga_charts as V
        kinds = ["graha", "bhava", "breakup", "vimsopaka", "vaiseshikamsa", "rashmis"]
        for i, b in enumerate(TestEngine.births()):
            for j, s in enumerate(self.VARIANTS):
                kind, d = kinds[(i + j) % 6], V.DIVISIONS[(i * 7 + j) % 23]
                got, want = both("POST", "/api/bars", {"birth": b, "settings": s, "kind": kind, "division": d})
                self.assertEqual(got, want, (i, s, kind, d))
        for bad in ({"kind": "nope"}, {"division": 13}, {"name": 5}):
            (es, _), (ps, _) = both("POST", "/api/bars", {"birth": TestEngine.births()[0], **bad})
            self.assertEqual((es, ps), (422, 422), bad)


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestDasaRoutes(unittest.TestCase):
    """The Dasas tab beside the Python: every dasa, its levels, the year definitions, each dasa's options and what a
    rasi dasa's Options type over the strengths."""

    @staticmethod
    def variant(rnd):
        """Settings that change the dasas, drawn at random: the year, the nakshatra dasas' seed and steps, each dasa's options."""
        coin = lambda p=.5: rnd.random() < p   # noqa: E731
        s = {"year_definition": rnd.choice([0, 7, 6, 3, 1, 4, 2]), "year_length": rnd.choice([360.0, 400.5]),
             "dasa_seed": rnd.randrange(21), "dasa_shift": rnd.randrange(9), "dasa_ad_method": rnd.randrange(6),
             "dasa_tribhagi": coin(.3), "dasa_reverse": coin(.3), "kalachakra_method": rnd.randrange(7), "kalachakra_rohini_leo": coin(),
             "narayana_varga": rnd.randrange(23), "lagnamsaka_varga": rnd.randrange(23), "padanathamsa_varga": rnd.randrange(23),
             "paryaya_varga": rnd.randrange(23), "sudasa_ad": rnd.randrange(5), "shoola_ad": rnd.randrange(3), "drig_parasara": coin(),
             "chara_exaltation": coin(), "moola_lagna": coin(.7), "moola_moon": coin(.7), "moola_sun": coin(.7), "moola_no_correction": coin(),
             "naisargika_no_lord": coin(), "naisargika_3_10": coin(), "naisargika_others": coin(), "tara_parasara": coin(),
             "tara_direction_from_star": coin(), "tara_sesham": rnd.randrange(3), "sudarsana_varga": rnd.randrange(23),
             "sudarsana_ad_lord": coin(), "buddhi_varga": rnd.randrange(23), "nodal_parasara": coin()}
        if coin(.2):
            s.update(ayanamsa="TROPICAL", sidereal_nakshatras_in_tropical=coin(.7))
        if coin(.2):
            s.update(d3=2, d9=1, d10=3)
        return s

    @staticmethod
    def typed(rnd):
        t = {}
        if rnd.random() < .5:
            t["aq"] = rnd.choice([7, 8])
        if rnd.random() < .5:
            t["sc"] = rnd.choice([3, 9])
        if rnd.random() < .4:
            t.update(start=rnd.randrange(12), start_exception=rnd.randrange(3))
        if rnd.random() < .4:
            t["stronger"] = [rnd.choice([None, 0, 1]) for _ in range(6)]
        if rnd.random() < .4:
            t["exception"] = [rnd.choice([None, 0, 1, 2]) for _ in range(6)]
        return t

    def test_every_dasa_and_its_levels(self):
        from server import dasas
        self.assertEqual(*both("GET", "/api/dasas"))
        births = TestEngine.births()
        for k, d in enumerate(dasas.listing()):
            for path in ([], [k % 3], [1, k % 4, 2]):
                body = {"birth": births[k % len(births)], "key": d["key"], "path": path}
                got, want = both("POST", "/api/dasa", body)
                self.assertEqual(got, want, body)

    def test_kept_dasas(self):
        # a built dasa is kept for the next request of its chart (dasa.rs natal_dasa): a chart a second later, other
        # settings, or Ayur Narayana's nodes is another dasa, never the kept one; asked again, the kept one is the same
        b = TestEngine.births()[0]
        later = dict(b, hour_local=b["hour_local"] + 1 / 3600)
        ayur = {"per_dasa": {"narayana_dasa_of_d_1_chart": {"option": 3}}}
        answers = []
        for body in ({"birth": b, "key": "vimsottari_dasa", "path": [2]}, {"birth": later, "key": "vimsottari_dasa", "path": [2]},
                     {"birth": b, "key": "vimsottari_dasa", "path": [2], "settings": {"year_definition": 0}},
                     {"birth": b, "key": "narayana_dasa_of_d_1_chart", "path": [1]},
                     {"birth": b, "key": "narayana_dasa_of_d_1_chart", "path": [1], "settings": ayur},
                     {"birth": b, "key": "vimsottari_dasa", "path": [2]}):
            got, want = both("POST", "/api/dasa", body)
            self.assertEqual(got, want, body)
            answers.append(got)
        self.assertNotEqual(answers[0], answers[1])
        self.assertNotEqual(answers[0], answers[2])
        self.assertEqual(answers[0], answers[5])
        match = {"bride": b, "groom": TestEngine.births()[1], "bride_name": "", "groom_name": ""}
        for _ in range(2):
            self.assertEqual(*both("POST", "/api/matching/compare", match))

    def test_options_years_and_typed_strengths(self):
        import random
        from server import dasas
        rnd = random.Random(3)
        listing = dasas.listing()
        for i, b in enumerate(TestEngine.births()[:2] + random_births(4, 7)):
            for d in listing[i % 2::2]:
                s = self.variant(rnd)
                if d["strengths"] and rnd.random() < .6:
                    per = {"typed": self.typed(rnd)}
                    if d["key"] == "narayana_dasa_of_d_1_chart":
                        per["option"] = rnd.choice([0, 1, 2, 3])   # 3: Ayur Narayana, the nodes' other signs
                    s["per_dasa"] = {d["key"]: per}
                body = {"birth": b, "settings": s, "key": d["key"], "path": [rnd.randrange(-2, 9) for _ in range(rnd.randrange(5))]}
                if rnd.random() < .2:
                    body["shift_minutes"] = rnd.choice([-90.5, 30, 1e3])
                got, want = both("POST", "/api/dasa", body)
                self.assertEqual(got, want, body)

    def test_best_dasa(self):
        # every condition, dignity and weakening comes up over these (each dasa but Sataabdika wins somewhere)
        import random
        rnd = random.Random(5)
        for b in TestEngine.births() + random_births(150, 11):
            s = {"combustion_by_motion": rnd.random() < .5, "combustion_classical": rnd.random() < .5, "nodal_parasara": rnd.random() < .5,
                 "moolatrikona_bphs": rnd.random() < .5, "weekday_definition": rnd.randrange(2), "d9": rnd.randrange(2), "d12": rnd.randrange(2)}
            if rnd.random() < .2:
                s["ayanamsa"] = rnd.choice(["RAMAN", "TROPICAL", "LAHIRI"])
            got, want = both("POST", "/api/dasa/best", {"birth": b, "settings": s})
            self.assertEqual(got, want, (b, s))

    def test_the_dasa_commands(self):
        # Locate an event, Entry chart, Dasa-Transit Correlation and Sum of longitudes, on random periods: the
        # rasi-bhukta (a sign under a graha's label), saptarshi (nakshatra lords), karaka and kalachakra cases each time
        import random
        from server import dasas
        rnd = random.Random(9)
        keys = [d["key"] for d in dasas.listing()]
        for b in TestEngine.births()[:4] + random_births(2, 13):
            for key in rnd.sample(keys, 5) + ["rasi_bhukta_vimsottari_dasa", "saptarshi_nakshatra_dasa", "karaka_dasa", "kalachakra_dasa"]:
                s = self.variant(rnd) if rnd.random() < .5 else {}
                path = [rnd.randrange(-1, 10) for _ in range(rnd.randrange(0, 6))]
                bodies = [("/api/dasa/sum_of_longitudes", {"path": path}), ("/api/dasa/entry_chart", {"path": path}),
                          ("/api/dasa/transit_correlation", {"path": [rnd.randrange(0, 9) for _ in range(rnd.randrange(2, 4))]}),
                          ("/api/dasa/locate", {"depth": rnd.randint(1, 6), "when": {
                              "year": b["year"] + rnd.randrange(-5, 110), "month": rnd.randint(1, 12), "day": rnd.randint(1, 31),
                              "hour_local": rnd.uniform(0, 23.99), "tz_east_hours": rnd.choice([0, 5.5, -7])}})]
                for route, extra in bodies:
                    body = {"birth": b, "settings": s, "key": key, **extra}
                    got, want = both("POST", route, body)
                    self.assertEqual(got, want, (route, body))
        for route, bad in [("/api/dasa/locate", {"when": {"year": 0, "month": 1, "day": 1, "hour_local": 1, "tz_east_hours": 0}}),
                           ("/api/dasa/locate", {"when": {"year": 2001, "month": 2, "day": 30, "hour_local": 1, "tz_east_hours": 0}}),
                           ("/api/dasa/entry_chart", {"path": []}), ("/api/dasa/entry_chart", {"key": "x", "path": [1]}),
                           ("/api/dasa/sum_of_longitudes", {"path": [99]}), ("/api/dasa/transit_correlation", {"path": [-1]})]:
            self.assertEqual(*both("POST", route, {"birth": TestEngine.births()[0], **bad}))   # the same status and detail
        for bad in ({"depth": 7, "when": {"year": 2001, "month": 2, "day": 3, "hour_local": 1, "tz_east_hours": 0}}, {}):
            (es, _), (ps, _) = both("POST", "/api/dasa/locate", {"birth": TestEngine.births()[0], **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_progressions(self):
        # every kind, division, nakshatra dasa and seed; a moment past the end of the dasa (the form's error, 422); a moved
        # chart's progressions (its Sun off its course: the nearest turn, where the Python searched for ever)
        import random
        divisions = [1, 9, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 108]
        from server import dasas
        rnd = random.Random(23)
        for b in TestEngine.births()[:8] + random_births(4, 41):
            for kind in ("solar", "nakshatra", "sudarsana", "bhrigu"):
                for _ in range(2):
                    s = {"d9": rnd.randrange(2), "d3": rnd.randrange(3)} if rnd.random() < .3 else {}
                    when = {"year": b["year"] + rnd.randrange(-3, 100), "month": rnd.randint(1, 12), "day": rnd.randint(1, 28),
                            "hour_local": rnd.uniform(0, 23.9), "tz_east_hours": 3.0}
                    body = {"birth": b, "settings": s, "kind": kind, "when": when, "division": rnd.choice(divisions),
                            "dasa": rnd.choice(sorted(dasas.NAK_FAMILY)), "seed": rnd.randrange(10)}
                    (es, eb), (ps, pb) = both("POST", "/api/modes/progression", body, crash_ok=True)
                    self.assertEqual(es, ps, body)
                    if ps != 500:
                        self.assertEqual(eb, pb, body)
        statuses = set()
        for b in TestEngine.births()[:4]:
            for arc in (100.0, -47.5, 359.0):
                for kind in ("solar", "sudarsana", "bhrigu", "nakshatra"):
                    when = {"year": b["year"] + rnd.randrange(1, 70), "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "hour_local": 9.0, "tz_east_hours": 0.0}
                    body = {"birth": dict(b, adjust={"arc": arc}), "kind": kind, "when": when, "division": rnd.choice([1, 9])}
                    (es, eb), (ps, pb) = both("POST", "/api/modes/progression", body)
                    self.assertEqual((es, eb), (ps, pb), body)
                    statuses.add(es)
        self.assertEqual(statuses, {200})
        late = dict(TestEngine.births()[0])
        when = {"year": late["year"] + 150, "month": 6, "day": 1, "hour_local": 12.0, "tz_east_hours": 0.0}
        body = {"birth": late, "kind": "nakshatra", "when": when, "dasa": "vimsottari_dasa"}
        (es, eb), (ps, pb) = both("POST", "/api/modes/progression", body)
        self.assertEqual((es, eb), (ps, pb))
        self.assertEqual(es, 422)
        self.assertIn("outside the dasa", eb["detail"])
        for bad in ({"kind": "x"}, {"kind": "solar", "division": 13}, {"kind": "solar", "seed": 10}, {"kind": "nakshatra", "dasa": "kalachakra_dasa"}):
            body = {"birth": TestEngine.births()[0], "when": {"year": 2001, "month": 2, "day": 3, "hour_local": 1, "tz_east_hours": 0}, **bad}
            (es, _), (ps, _) = both("POST", "/api/modes/progression", body)
            self.assertEqual((es, ps), (422, 422), bad)

    def test_errors_and_what_is_left_to_the_python(self):
        b = TestEngine.births()[0]
        self.assertEqual(*both("POST", "/api/dasa", {"birth": b, "key": "nope"}))   # 404 "no such dasa: nope"
        for bad in ({"path": [0] * 6}, {"path": [99]}, {"key": "kalachakra_dasa", "path": [0, 0, 0, 40]}):
            self.assertEqual(*both("POST", "/api/dasa", {"birth": b, **bad}))      # 422, the same detail
        for bad in ({"key": 5}, {"path": "x"}, {"path": [1.5]}, {"shift_minutes": "x"}):
            (es, _), (ps, _) = both("POST", "/api/dasa", {"birth": b, **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        for bad in ({"kind": 3, "span_days": 30}, {"kind": 1, "span_days": 0}, {"kind": 5, "span_days": 30, "counts": "x"}):
            (es, _), (ps, _) = both("POST", "/api/dasa", {"birth": b, "event": bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_a_derived_charts_dasa(self):
        # a return, pravesha or other event chart: the dasa fitted to its span, a Tajaka chart's seeds from the natal
        # chart (moved on by its years, the Muntha's sign, a natal point's sign) or its own, and the commands on it
        import random
        from server import dasas
        rnd = random.Random(17)
        keys = [d["key"] for d in dasas.listing()]
        routes = ["/api/dasa", "/api/dasa", "/api/dasa/sum_of_longitudes", "/api/dasa/entry_chart", "/api/dasa/locate",
                  "/api/dasa/transit_correlation"]
        for n in TestEngine.births()[:3] + random_births(2, 21):
            for key in keys[::2] if rnd.random() < .5 else keys[1::2]:
                kind = rnd.choice([1, 1, 2, 5, 5])
                ev = {"kind": kind, "name": rnd.choice(["", "Solar return", "Lunar return", "Moon", "Entry Ve MD"]),
                      "span_days": rnd.choice([365.2564, 29.53, 354.4, 3652.4, 12.0])}
                if kind == 1:
                    ev["counts"] = rnd.choice([[30], [41], [30, 4], []])
                s = self.variant(rnd) if rnd.random() < .5 else {}
                # each Muntha method, past whole years too (the engine's fix, _engine_fixes)
                s.update({"muntha_method": rnd.choice([0, 1, 1, 2]),
                          "special_year_tajaka": rnd.random() < .7, "special_year_tp": rnd.random() < .7, "dasa_sesham_mundane": rnd.random() < .5})
                if rnd.random() < .5:
                    s["per_dasa"] = {key: {"tajaka_seed": rnd.choice(["event", "natal", "default"])}}
                d = dict(n, year=n["year"] + rnd.randrange(1, 60), month=rnd.randint(1, 12), day=rnd.randint(1, 28))
                route = rnd.choice(routes)
                body = {"birth": d, "natal": n if rnd.random() < .8 else None, "settings": s, "key": key, "event": ev,
                        "path": [rnd.randrange(0, 9) for _ in range(rnd.randrange(0 if route == "/api/dasa" else 1, 4))]}
                if route == "/api/dasa/locate":
                    body.update(depth=3, when={"year": d["year"], "month": d["month"], "day": d["day"], "hour_local": 12.0, "tz_east_hours": 0})
                got, want = both("POST", route, body)
                self.assertEqual(got, want, (route, body))


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestLongevity(unittest.TestCase):
    def test_longevity(self):
        # every section under the longevity settings and the ones its methods read (houses, combustion, vaiseshikamsa,
        # arudhas, the dasa years, nodes and dignities, varga schemes)
        import random
        rnd = random.Random(41)
        variants = [{"house_type": 0}, {"house_type": 3}, {"combustion_classical": True, "combustion_by_motion": False}, {"swarudha": 3},
                    {"arudha_exceptions_bhava": False, "arudha_nodes": False}, {"year_definition": 0}, {"nodes": "true", "ayanamsa": "RAMAN"},
                    {"nodal_parasara": True, "moolatrikona_bphs": True}, {"d9": 1, "d3": 2}]
        for b in TestEngine.births() + random_births(12, 71):
            s = {"longevity_orbs": rnd.random() < .6, "longevity_saturn": rnd.randrange(3), "longevity_jupiter": rnd.random() < .7,
                 "longevity_outer_years": rnd.random() < .5, "longevity_pairs_figure": rnd.choice(["rectified", "literal"])}
            if rnd.random() < .5:
                s.update(rnd.choice(variants))
            got, want = both("POST", "/api/longevity", {"birth": b, "settings": s})
            self.assertEqual(got, want, (b, s))


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestModeCharts(unittest.TestCase):
    """The charts a mode makes that are not a moment (a birth's `adjust`: a progression's arc or moved grahas, a Prasna
    lagna, a Tajaka chart's Muntha) through every ported route, beside the Python."""

    VIEWS = ["standard", "with_graha_arudhas", "upagraha", "graha_arudha", "varnada", "chara_karaka", "special_lagna"]

    @staticmethod
    def python(route, body):
        with mock.patch.object(engine, "ON", False):
            r = client(False).post(route, json=body)
        return r.json() if r.status_code == 200 else {}

    def mode_chart(self, rnd, b, s):
        r = rnd.random()
        if r < .3:
            kind = rnd.choice(["nakshatra", "sudarsana", "bhrigu"])
            when = {"year": b["year"] + rnd.randrange(1, 60), "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "hour_local": 10.0, "tz_east_hours": 0}
            return self.python("/api/modes/progression", {"birth": b, "settings": s, "kind": kind, "when": when, "division": rnd.choice([1, 9, 10])}).get("birth")
        if r < .5:
            body = {"birth": b, "settings": s, "year": b["year"] + rnd.randrange(1, 60), "month": rnd.choice([0, 0, 3])}
            return self.python("/api/modes/tajaka", body).get("birth")
        if r < .7:
            body = {"birth": b, "kind": rnd.choice(["108", "249", "nadi"]), "n": rnd.randint(1, 108), "replace": rnd.random() < .4}
            return self.python("/api/modes/prasna", body).get("birth")
        if r < .9:
            return {**b, "adjust": {"arc": rnd.uniform(-400, 400), "lons": {"Moon": rnd.uniform(0, 359)}}}
        return {**b, "adjust": {}}

    def test_every_route_on_a_mode_chart(self):
        import random
        from core_logic import varga_charts as V
        rnd = random.Random(31)
        for b0 in TestEngine.births()[:6] + random_births(3, 51):
            for _ in range(4):
                s = rnd.choice([{}, {"d9": 1}, {"ayanamsa": "RAMAN"}, {"swarudha": 3}, {"muntha_method": 0}, {"muntha_method": 2}])
                b = self.mode_chart(rnd, b0, s)
                if not b:
                    continue
                d = rnd.choice(V.DIVISIONS)
                reqs = [("/api/chart", {"birth": b, "settings": s}),
                        ("/api/panel", {"birth": b, "settings": s, "view": rnd.choice(self.VIEWS),
                                        "spec": rnd.choice([{"kind": "varga", "d": d}, {"kind": "bhava", "d": rnd.choice([1, 9])}])}),
                        ("/api/panel", {"birth": b, "settings": s, "spec": {"kind": "bhava", "d": 1}, "natal": b0}),
                        ("/api/key_info", {"birth": b, "settings": s, "division": d}),
                        ("/api/ashtakavarga", {"birth": b, "settings": s, "division": d}),
                        ("/api/strengths", {"birth": b, "settings": s}),
                        ("/api/bars", {"birth": b, "settings": s, "kind": rnd.choice(["graha", "bhava", "vimsopaka"]), "division": d}),
                        ("/api/aspect_table", {"birth": b, "settings": s, "division": d, "ref": rnd.randrange(10)}),
                        ("/api/yogas", {"birth": b, "settings": s, "group": rnd.randrange(11), "division": 1, "bhava": True}),
                        ("/api/dasa", {"birth": b, "settings": s, "key": rnd.choice(["vimsottari_dasa", "narayana_dasa_of_d_1_chart", "moola_dasa"]), "path": [1]}),
                        ("/api/dasa/best", {"birth": b, "settings": s}),
                        ("/api/longevity", {"birth": b, "settings": s}),
                        ("/api/basics", {"birth": b, "settings": s}),
                        ("/api/amsa", {"birth": b, "settings": s, "division": rnd.choice([9, 60, 150])}),
                        ("/api/houses", {"birth": b, "settings": s, "ref": rnd.randrange(10)}),
                        ("/api/kp", {"birth": b, "settings": s, "ref": rnd.randrange(10)}),
                        ("/api/table", {"birth": b, "settings": s, "view": rnd.choice(["rasis", "varga_longitudes", "aspects", "sahams", "avasthas_parashara",
                                                                                         "kakshyas", "pushkaras", "brahma", "friends_compound"]),
                                        "varga": d})]
                for route, body in reqs:
                    got, want = both("POST", route, body)
                    self.assertEqual(got, want, (route, body))


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestSearches(unittest.TestCase):
    """core_logic/time_search beside the engine's search.rs on random moments, bodies and targets under settings that
    change them (the ayanamsa kinds, true nodes, topocentric, Swiss Ephemeris 2.02, a star on the invariable plane), and
    the routes built on it."""

    CFGS = [E.EphemerisConfig(), dataclasses.replace(E.EphemerisConfig(), ayanamsa="LAHIRI", nodes="true"),
            dataclasses.replace(E.EphemerisConfig(), ayanamsa="TROPICAL"),
            dataclasses.replace(E.EphemerisConfig(), ayanamsa="PUSHYA_PAKSHA", swisseph_202=True),
            dataclasses.replace(E.EphemerisConfig(), ayanamsa="CUSTOM_STAR", custom_star=",alVir", custom_star_fixed_plane=True),
            dataclasses.replace(E.EphemerisConfig(), ayanamsa="RAMAN", topocentric=True, nodes="true")]
    BIRTHS = [E.BirthData(1990, 5, 17, 14.5, 5.5, 77.59, 12.97, 920.0, True, "", 1010.0, 25.0), E.BirthData(1869, 10, 2, 7.2, 4.8, 69.6, 21.64),
              E.BirthData(2001, 1, 20, 23.9, -5.0, -74.0, 40.7), E.BirthData(1950, 6, 21, 12.0, 0.0, 18.0, 69.6)]

    def same(self, name, python, *args):
        """The engine's function beside the Python's: the same answer, or both refuse (a search that finds nothing, a
        house system the latitude has none of)."""
        try:
            want = json.loads(json.dumps(python()))
        except Exception:
            want = "raises"
        try:
            got = call(name, *args)
        except ValueError:
            got = "raises"
        self.assertEqual(got, want, (name, args[:6]))

    def test_longitude_events(self):
        # a body, a difference, a sum or a midpoint reaching a value, forward or back, the lagna's too, with a stop
        import random
        from core_logic import time_search as S
        rnd = random.Random(1)
        for k in range(60):
            cfg, birth = self.CFGS[k % len(self.CFGS)], self.BIRTHS[k % len(self.BIRTHS)]
            jd = rnd.uniform(2380000, 2490000)
            a = rnd.randrange(0 if k % 5 == 0 else 1, 10)
            b = rnd.choice([None, None, rnd.randrange(1, 10)])
            b = None if b == a else b
            mode = rnd.choice(["diff", "diff", "sum", "mid"]) if b is not None else "diff"
            target, back = rnd.choice([0.0, 30.0, 180.0, rnd.uniform(0, 360), -1.5]), rnd.random() < .5
            stop = jd + rnd.choice([5, 40, 400]) if (rnd.random() < .3 and not back) else None
            self.same("ts.longitude_event", lambda: S.longitude_event(jd, a, target, b, mode, back, cfg, birth, stop),
                      jd, a, target, b, mode, back, dataclasses.asdict(cfg), dataclasses.asdict(birth), stop)

    def test_rising_by_the_disc_in_the_surya_siddhanta_model(self):
        # the model gives no distances: its own discs by the true motion (the Sun on the Moon's orbit, the grahas' mean
        # discs), or the drik distance; the Moon's rising and the user's special lagna from the Sun to Saturn
        import random
        from core_logic import time_search as S
        rnd = random.Random(41)
        for k in range(8):
            birth = self.BIRTHS[k % 3]
            cfg = dataclasses.replace(E.EphemerisConfig(), siddhanta=1, ayanamsa=rnd.choice(["SSS", "LAHIRI"]), sss_discs=k % 2)
            c, bj = dataclasses.asdict(cfg), dataclasses.asdict(birth)
            jd, p, sd, back = birth.jd_ut + rnd.uniform(-3, 3), rnd.choice([2, 2, 1, 3, 4, 5, 6, 7]), 1 + k // 2 % 2, rnd.random() < .5
            self.same("ts.ecliptic_rise_set", lambda: S.ecliptic_rise_set(jd, p, birth, sd, back, cfg), jd, p, bj, sd, back, c)
            self.same("ts.special_lagna", lambda: S.special_lagna(birth, p, 5, True, sd, cfg), bj, p, 5, True, sd, c)
            self.assertEqual(len(call("ts.ecliptic_rise_set", jd, p, bj, sd, back, c)), 2)     # found, not both refusing
        moon = E.planet_positions(self.BIRTHS[0].jd_ut, dataclasses.replace(E.EphemerisConfig(), siddhanta=1))["Moon"]["speed"]
        self.assertTrue(12.0 < moon < 15.5)

    def test_every_search(self):
        import random
        from core_logic import time_search as S
        rnd = random.Random(2)
        for k in range(10):
            cfg, birth = self.CFGS[k % len(self.CFGS)], self.BIRTHS[k % len(self.BIRTHS)]
            c, bj = dataclasses.asdict(cfg), dataclasses.asdict(birth)
            jd = rnd.uniform(2380000, 2490000)
            name = rnd.choice(["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu", "Uranus", "Neptune", "Pluto"])
            part, speed = rnd.choice([30.0, 360.0 / 27.0]), rnd.choice([None, S.MAX_SPEED[name]])
            span, step = (40.0, 3.0) if name == "Moon" else (400.0, 10.0)
            outer = name in ("Uranus", "Neptune", "Pluto")     # Finance reads them without a place
            lon = (lambda t: E.planet_positions(t, cfg, include_outer=True)[name]["lon"]) if outer else E.longitude_func(name, cfg, birth)
            self.same("ts.part_entries", lambda: S.part_entries(lon, jd, jd + span, part, step, speed), name, jd, jd + span, part, step, speed, c,
                      None if outer else bj)
            p, fwd, back = rnd.randrange(3, 10), rnd.random() < .5, rnd.random() < .5
            if not (p >= 8 and cfg.nodes == "mean"):     # the mean nodes never turn: the Python would search for ever
                self.same("ts.retrograde_station", lambda: S.retrograde_station(jd, p, fwd, cfg), jd, p, fwd, c)
                self.same("ts.retrograde_period", lambda: S.retrograde_period(jd, p, fwd, cfg), jd, p, fwd, c)
            a, b, tg = rnd.randrange(1, 10), rnd.choice([None, 1, 2]), rnd.uniform(0, 360)
            b = None if b == a else b
            for fn in ("event_period", "half_cycle_period"):
                self.same("ts." + fn, lambda: getattr(S, fn)(jd, a, tg, b, "diff", back, cfg, birth), jd, a, tg, b, "diff", back, c, bj)
            m, pv = rnd.choice([1, 2, 3, 9, 12, 60]), rnd.randrange(1, 10)
            self.same("ts.varga_window", lambda: S.varga_window(jd, pv, m, cfg, birth), jd, pv, m, c, bj)
            ps, sg = rnd.randrange(1, 10), rnd.choice([None, rnd.randrange(12)])
            self.same("ts.sign_window", lambda: S.sign_window(jd, ps, sg, back, cfg, birth), jd, ps, sg, back, c, bj)
            pr, sd = rnd.randrange(1, 10), rnd.randrange(4)
            self.same("ts.ecliptic_rise_set", lambda: S.ecliptic_rise_set(jd, pr, birth, sd, back, cfg), jd, pr, bj, sd, back, c)
            system, rl = rnd.choice(["EQUAL", "PLACIDUS", "RASI", "EQUAL_PADA", "KOCH"]), rnd.uniform(0, 360)
            self.same("ts.cusps_by_reference", lambda: S.cusps_by_reference(birth, rl, system, cfg), bj, rl, system, c)
            spd, nr = rnd.choice([1, 5, 12]), rnd.random() < .5
            self.same("ts.special_lagna", lambda: S.special_lagna(birth, pr, spd, nr, sd, cfg), bj, pr, spd, nr, sd, c)
            sign, trop, d = rnd.randrange(12), rnd.random() < .5, rnd.randrange(6)
            self.same("ts.solar_year", lambda: S.solar_year(jd, back, sign, trop, cfg), jd, back, sign, trop, c)
            self.same("ts.solar_month", lambda: S.solar_month(jd, back, trop, cfg), jd, back, trop, c)
            self.same("ts.lunar_year", lambda: S.lunar_year(jd, back, d, sign, cfg), jd, back, d, sign, c)
            self.same("ts.lunar_month", lambda: S.lunar_month(jd, back, d, cfg), jd, back, d, c)
            self.same("ts.lunar_day", lambda: S.lunar_day(jd, back, cfg), jd, back, c)
            self.same("ts.fortnight", lambda: S.fortnight(jd, back, cfg), jd, back, c)
            kind, eb = rnd.choice(["solar", "lunar"]), rnd.choice([None, birth])
            self.same("next_eclipse", lambda: E.next_eclipse(jd, kind, eb, back, cfg), jd, kind, eb and dataclasses.asdict(eb), back, c)
            pts = [rnd.uniform(0, 360) for _ in range(10)]
            dg, mi, se, after = rnd.uniform(0, 30), rnd.randrange(60), rnd.uniform(0, 60), rnd.random() < .5
            for frm, val, kw in (("planet", 3, {"planet": 3}), ("saham", 123.4, {"saham": 123.4}), ("sign", 7, {"sign": 7}),
                                 ("midpoint", [2, 9], {"midpoint": (2, 9)}), ("none", None, {})):
                self.same("ts.special_point", lambda: S.special_point(pts, dg, mi, se, after, **kw), pts, dg, mi, se, after, frm, val)

    def test_the_calendar_year(self):
        # the Calendar tab: signs, retrogressions, gandanta, combustion (both rules), conjunctions, eclipses, samvatsaras
        import random
        rnd = random.Random(6)
        variants = [{}, {"combustion_classical": True}, {"nodes": "true", "ayanamsa": "LAHIRI"}, {"ayanamsa": "TROPICAL"}, {"ayanamsa": "PUSHYA_PAKSHA"}]
        for i, b in enumerate(TestEngine.births()[:3] + random_births(2, 61)):
            body = {"birth": b, "settings": variants[i % len(variants)], "year": rnd.choice([1800, 1947, 2024, 2025, 2400, rnd.randrange(1800, 2401)])}
            self.assertEqual(*both("POST", "/api/timeline", body), body)
        for bad in (1799, 2401, "x", None):
            (es, _), (ps, _) = both("POST", "/api/timeline", {"birth": TestEngine.births()[0], "year": bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_muhurta(self):
        # the Muhurta tab: a day's panchang and muhurtas under each lunar month naming, and the finder for every event over
        # a month, for a person too (tarabala, chandrabala), at places across the globe
        import random
        rnd = random.Random(8)
        self.assertEqual(*both("GET", "/api/muhurta/events"))
        events = [e["id"] for e in both("GET", "/api/muhurta/events")[0][1]]
        places = TestEngine.births()[:4] + random_births(3, 81)
        for i, b in enumerate(places):
            day = dict(b, year=rnd.choice([1990, 2024, 2025, 2026]), month=rnd.randint(1, 12), day=rnd.randint(1, 28))
            body = {"birth": day, "lunar": ["purnimanta", "amanta", "saura"][i % 3], "settings": rnd.choice([{}, {"ayanamsa": "LAHIRI"}, {"sunrise_definition": 2}])}
            self.assertEqual(*both("POST", "/api/muhurta/day", body), body)
        for i, ev in enumerate(events):
            b = places[i % len(places)]
            body = {"birth": dict(b, year=rnd.choice([2024, 2025, 2026]), month=rnd.randint(1, 12)), "event": ev,
                    "natal": places[(i + 1) % len(places)] if i % 2 else None}
            self.assertEqual(*both("POST", "/api/muhurta/find", body), body)
        for bad in ({"event": "nope"}, {"event": 5}, {}):
            (es, _), (ps, _) = both("POST", "/api/muhurta/find", {"birth": places[0], **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        self.assertEqual(*both("POST", "/api/muhurta/find", {"birth": places[0], "event": "nope"}))   # the detail too

    def test_kept_day_pages(self):
        # the day pages' answers are kept whole for the same request (api/mod.rs KEPT_ROUTES), keyed by the settings
        # with their defaults too: a default changed under the same body is another answer, never the kept one
        from server import settings as SET
        body = json.dumps({"birth": TestEngine.births()[0], "offset": 0, "days": 3}).encode()
        ask = lambda: engine.ENGINE.handle("POST", "/api/panchanga", "", body)  # noqa: E731
        first = ask()
        self.assertEqual(first, ask())
        defaults = {o["key"]: o["default"] for o in SET.OPTIONS}
        try:
            engine.ENGINE.set_defaults(json.dumps(dict(defaults, ayanamsa="RAMAN" if defaults["ayanamsa"] != "RAMAN" else "LAHIRI")))
            self.assertNotEqual(first, ask())
        finally:
            engine.ENGINE.set_defaults(json.dumps(defaults))
        self.assertEqual(first, ask())

    def test_panchanga(self):
        # the Panchanga tab (days from an offset) and its Copy menu: the monthly panchanga, its DP format with the rising
        # signs, the ephemeris at 5:30 am, and the movements (sign and nakshatra entries, the aspects of Jyotish)
        import random
        rnd = random.Random(9)
        places = TestEngine.births()[:4] + random_births(3, 91)
        variants = [{}, {"ayanamsa": "LAHIRI", "nodes": "true"}, {"sunrise_definition": 2}, {"ayanamsa": "TROPICAL"}]
        for i, b in enumerate(places):
            body = {"birth": b, "settings": variants[i % len(variants)], "offset": rnd.randrange(-4000, 4000), "days": rnd.randint(1, 31)}
            self.assertEqual(*both("POST", "/api/panchanga", body), body)
        for i, kind in enumerate(["panchanga", "dp", "ephemeris", "movements"] * 2):
            body = {"birth": places[i % len(places)], "settings": variants[i % len(variants)], "kind": kind, "year": rnd.choice([1900, 1980, 2025]),
                    "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "days": rnd.choice([1, 7, 31])}
            self.assertEqual(*both("POST", "/api/panchanga/text", body), body)
        for bad in ({"kind": "x", "year": 2025, "month": 1}, {"kind": "dp", "year": 2025, "month": 13}, {"kind": "dp", "month": 1},
                    {"kind": "dp", "year": 2025, "month": 1, "days": 367}):
            (es, _), (ps, _) = both("POST", "/api/panchanga/text", {"birth": places[0], **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        (es, _), (ps, _) = both("POST", "/api/panchanga", {"birth": places[0], "days": 32})
        self.assertEqual((es, ps), (422, 422))

    def test_festivals(self):
        # every regional calendar's observances of a year at places across the globe (the far north's moonrises too), the
        # other calendars' dates of each, and each day's tithi and month
        import random
        rnd = random.Random(10)
        self.assertEqual(*both("GET", "/api/festivals/calendars"))
        cals = [c["id"] for c in both("GET", "/api/festivals/calendars")[0][1]]
        polar = {"year": 2024, "month": 6, "day": 21, "hour_local": 12.0, "tz_east_hours": 1.0, "longitude_east": 18.0, "latitude": 69.6, "place": "Tromso"}
        places = TestEngine.births()[:3] + random_births(2, 101) + [polar]
        for i, b in enumerate(places):
            body = {"birth": dict(b, year=rnd.choice([1900, 1990, 2025, 2031])), "calendar": cals[i % len(cals)],
                    "settings": rnd.choice([{}, {"ayanamsa": "LAHIRI"}, {"ayanamsa": "PUSHYA_PAKSHA", "sunrise_definition": 1}])}
            self.assertEqual(*both("POST", "/api/festivals", body), body)
        for cal in cals:     # each calendar of one place-year (the engine keeps the year, as the Python does)
            self.assertEqual(*both("POST", "/api/festivals", {"birth": places[0], "calendar": cal}), cal)
        self.assertEqual(*both("POST", "/api/festivals", {"birth": places[0], "calendar": "nope"}))   # 422, its detail
        for y in (1, 9999):
            (es, _), (ps, _) = both("POST", "/api/festivals", {"birth": dict(places[0], year=y)})
            self.assertEqual(es, ps, y)

    def test_the_modes_searches(self):
        # the Mundane form's every chart (the calendar charts, eclipses, a body's change of part, conjunctions, stations,
        # a swearing-in) with their errors, the angular return, the Special Search (a natal point, sahama or sign, in
        # vargas too), and the Transit, Prasna, Nisheka and Lifecycle modes
        import random
        rnd = random.Random(12)
        self.assertEqual(*both("GET", "/api/sahams"))
        kinds = ["solar_year", "solar_month", "lunar_year", "lunar_month", "lunar_day", "fortnight", "ardra", "eclipse", "planet_transit", "conjunction",
                 "stationary", "swearing_in"]
        divs = ["Rasi", "Nakshatra", "Navamsa", "D-2", "D-3", "D-10", "D-60", "D-144"]
        births = TestEngine.births()[:4] + random_births(2, 3)
        for i, b in enumerate(births):
            for kind in kinds[i % 2::2]:
                body = {"birth": b, "kind": kind, "backward": rnd.random() < .5, "in_mode": rnd.random() < .3, "body": rnd.randrange(10),
                        "other": rnd.randrange(10), "angle": rnd.choice([0.0, 180.0, 90.0, rnd.uniform(0, 359)]), "division": rnd.choice(divs),
                        "eclipse": rnd.choice(["lunar", "solar", "local"]), "at_max": rnd.random() < .5, "years": rnd.choice([0.0, 1.0, 2.5]),
                        "days": rnd.choice([0.0, 10.0])}
                if rnd.random() < .3:
                    body["settings"] = rnd.choice([{"lunar_month_kind": 0, "lunar_tropical": True}, {"solar_tropical": True, "solar_year_sign": 3},
                                                   {"nodes": "true"}, {"lunar_month_kind": 2, "lunar_year_sign": 5}])
                self.assertEqual(*both("POST", "/api/modes/mundane", body), body)
        for i, b in enumerate(births):
            when = {"year": b["year"] + rnd.randrange(1, 70), "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "hour_local": rnd.uniform(0, 23.9),
                    "tz_east_hours": rnd.choice([0, 5.5, -5])}
            reqs = [("/api/modes/angular_return", {"birth": b, "when": when, "a": rnd.randint(1, 9), "b": rnd.randint(1, 9), "backward": rnd.random() < .5}),
                    ("/api/modes/transit", {"birth": b, "when": when}),
                    ("/api/modes/nisheka", {"birth": b, "settings": rnd.choice([{}, {"ayanamsa": "LAHIRI"}])}),
                    ("/api/modes/lifecycle", {"birth": b, "n": rnd.choice([1, -1]), "settings": rnd.choice([{}, {"lifecycle_kind": "TITHI"}, {"lifecycle_years": 60.0}])})]
            for _ in range(3):
                tgt = rnd.choice(["planet", "saham", "sign"])
                reqs.append(("/api/modes/special_search", {"birth": b, "when": when, "body": rnd.randrange(10), "offset": rnd.choice([0.0, 90.0, rnd.uniform(0, 359)]),
                                                           "ahead": rnd.random() < .5, "target": tgt, "value": rnd.randint(0, {"planet": 9, "saham": 35, "sign": 11}[tgt]),
                                                           "backward": rnd.random() < .5, "division": rnd.choice([1, 1, 9, 10, 60])}))
            for kind in ("108", "249", "nadi"):
                reqs.append(("/api/modes/prasna", {"birth": b, "kind": kind, "n": rnd.randint(0, {"108": 109, "249": 250, "nadi": 1801}[kind]),
                                                   "replace": rnd.random() < .5, "years": rnd.choice([0.0, 1.0]), "days": rnd.choice([0.0, 30.0])}))
            for route, body in reqs:
                self.assertEqual(*both("POST", route, body), body)
        for bad in ({"target": "sign", "value": 12}, {"division": 13}, {"body": 10}):
            body = {"birth": births[0], "when": {"year": 2001, "month": 2, "day": 3, "hour_local": 1, "tz_east_hours": 0}, **bad}
            (es, _), (ps, _) = both("POST", "/api/modes/special_search", body)
            self.assertEqual((es, ps), (422, 422), bad)

    def test_the_tajaka_and_pravesha_charts(self):
        # the Tajaka chart of a year narrowed to its finer periods (each Muntha method, past whole years too, each Tajaka
        # year and the sunrise chart), the Tithi Pravesha year, months
        # and days, and the Tithi, Nakshatra and Yoga Pravesha of each period, before or after a moment
        import random
        rnd = random.Random(13)
        births = TestEngine.births()[:5] + random_births(2, 31)
        for i, b in enumerate(births):
            for _ in range(3):
                s = rnd.choice([{}, {"muntha_method": 0}, {"muntha_method": 2}, {"tajaka_tropical": True}, {"tajaka_true_year": False},
                                {"tajaka_tropical": True, "tajaka_true_year": False}, {"d9": 1}])
                body = {"birth": b, "settings": s, "year": b["year"] + rnd.randrange(0, 90), "sunrise": rnd.random() < .3}
                if rnd.random() < .6:
                    body["month"] = rnd.randint(1, 12)
                    if rnd.random() < .5:
                        body.update(d25=rnd.randint(1, 12), h5=rnd.choice([0, rnd.randint(1, 12)]))
                (es, eb), (ps, pb) = both("POST", "/api/modes/tajaka", body, crash_ok=True)
                self.assertEqual(es, ps, body)
                if ps != 500:
                    self.assertEqual(eb, pb, body)
            s = rnd.choice([{}, {"tp_solar_month": False}, {"ayanamsa": "LAHIRI"}])
            y = b["year"] + rnd.randrange(0, 60)
            when = {"year": y, "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "hour_local": rnd.uniform(0, 23.9), "tz_east_hours": rnd.choice([0, 5.5])}
            reqs = [("/api/modes/tithi_pravesha", {"birth": b, "settings": s, "year": y, "month": rnd.choice([0, 0, 1, 5, 13]), "day": rnd.choice([0, 0, 1, 15, 30])}),
                    ("/api/modes/tithi_pravesha/months", {"birth": b, "settings": s, "year": y})]
            reqs += [("/api/modes/pravesha", {"birth": b, "when": when, "kind": kind, "period": rnd.choice(["annual", "monthly", "fortnightly", "daily"]),
                                              "before": rnd.random() < .5}) for kind in ("tithi", "nakshatra", "yoga")]
            for route, body in reqs:
                self.assertEqual(*both("POST", route, body), body)
        self.assertEqual(*both("POST", "/api/modes/tajaka", {"birth": births[0], "year": births[0]["year"] - 1}))   # 422, its detail
        self.assertEqual(*both("POST", "/api/modes/tithi_pravesha", {"birth": births[0], "year": 9001}))

    def test_the_transits_tab(self):
        # the Basic Transit Results views (each reference and varga), the Transit Calendar (steps, items, offsets; the
        # murthis kept from row to row) and Longitude Correlation (Parasara's rule and the three by orb)
        import random
        from core_logic import varga_charts as V
        rnd = random.Random(14)
        births = TestEngine.births()[:5] + random_births(2, 41)
        for i, nb in enumerate(births):
            tb = dict(births[(i + 3) % len(births)], year=rnd.choice([2024, 2026, 1990]))
            s = rnd.choice([{}, {"arudha_exceptions_bhava": False}, {"d9": 1, "d10": 2}, {"ayanamsa": "LAHIRI"}, {"av_definition": 0, "av_parasara_0": False}])
            reqs = [("/api/transit", {"birth": tb, "natal": nb, "settings": s, "reference": rnd.randrange(3), "natal_varga": rnd.choice(V.DIVISIONS),
                                      "transit_varga": rnd.choice([1, 1, 9, 10])}),
                    ("/api/transit/calendar", {"birth": tb, "natal": nb, "settings": s, "step": rnd.choice([1.0, 0.5, 7.0, 30.0]), "count": rnd.randint(1, 20),
                                               "items": rnd.sample(["moon", "lagna", "tara", "murthi", "av", "kakshya"], rnd.randint(1, 6)),
                                               "natal_varga": rnd.choice([1, 9]), "transit_varga": rnd.choice([1, 9, 10]), "offset": rnd.choice([0, 3, 100])})]
            reqs += [("/api/transit/correlation", {"birth": tb, "natal": nb, "settings": s, "threshold": rnd.choice([80.0, 50.0, 95.0]), "rule": rule,
                                                   "orb": rnd.choice([1.0, 4.0, 10.0]), "division": rnd.choice([1, 9, 10, 60])}) for rule in (0, 1, 2, 3)]
            for route, body in reqs:
                self.assertEqual(*both("POST", route, body), body)
        for bad in ({"step": 0}, {"count": 101}, {"items": ["x"]}, {"offset": 4001}):
            (es, _), (ps, _) = both("POST", "/api/transit/calendar", {"birth": births[0], "natal": births[1], **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_laghu_parasari(self):
        # every mode (1 to 5 bodies), the lagna added or not, the divisions counted by sign or by longitude, and a derived
        # chart's ages fitted to its span (one cycle or all)
        import random
        rnd = random.Random(15)
        for i, b in enumerate(TestEngine.births()[:3] + random_births(1, 51)):
            for mode in range(6):
                if (i + mode) % 2:
                    continue
                body = {"birth": b, "mode": mode, "added": rnd.choice([None, "Lagna", "Hora Lagna", "Indu Lagna", "Sree Lagna"]),
                        "division": rnd.choice([1, 9, 10, 3, 60]), "count_signs": rnd.random() < .6, "one_cycle": rnd.random() < .5,
                        "span_days": rnd.choice([None, None, 365.2564, 30.0])}
                self.assertEqual(*both("POST", "/api/laghu_parasari", body), body)

    def test_pinda_transits(self):
        # Jupiter's and Saturn's last visits to a star and a sign since birth, each pass with its Vimsottari MD-AD-PD
        import random
        rnd = random.Random(16)
        for b in TestEngine.births()[:3] + random_births(2, 61):
            body = {"birth": b, "star": rnd.randrange(27), "sign": rnd.randrange(12),
                    "settings": rnd.choice([{}, {"year_definition": 1}, {"ayanamsa": "LAHIRI"}, {"dasa_ad_method": 2}])}
            self.assertEqual(*both("POST", "/api/pinda-transits", body), body)
        (es, _), (ps, _) = both("POST", "/api/pinda-transits", {"birth": TestEngine.births()[0], "star": 27, "sign": 0})
        self.assertEqual((es, ps), (422, 422))

    def test_finance_events(self):
        # the Finance tab's overlays over windows that overlap (kept 60-day blocks taken, new ones searched side by side,
        # a period found in two searches taken once): sign entries, conjunctions and oppositions (the outer planets' too),
        # retrogression and combustion (both rules), the chosen tithis, eclipses, before 1970 too, and the span's limits
        import random
        rnd = random.Random(17)
        day = 86400000
        for i, b in enumerate(TestEngine.births()[:3] + random_births(1, 71)):
            base = rnd.choice([1700000000000, 1600000000000, -300000000000, 1735000000000]) + i * 7 * day
            s = rnd.choice([{}, {"combustion_classical": True}, {"ayanamsa": "LAHIRI", "nodes": "true"}])
            for a, z in ((base, base + 90 * day), (base + 20 * day, base + 140 * day), (base - 200 * day, base + 30 * day), (base + 7 * day, base + 8 * day)):
                body = {"birth": b, "settings": s, "start_ms": a, "end_ms": z, "tithis": rnd.choice([[15, 30], [8, 23], [1, 15]]),
                        "kinds": rnd.choice([None, ["ingress", "station"], ["conjunction"], ["phase", "eclipse", "combustion"], []])}
                self.assertEqual(*both("POST", "/api/finance/events", body), body)
        for bad in ({"start_ms": 10, "end_ms": 5}, {"start_ms": 0, "end_ms": 4 * 365 * day}):
            self.assertEqual(*both("POST", "/api/finance/events", {"birth": TestEngine.births()[0], **bad}))
        (es, _), (ps, _) = both("POST", "/api/finance/events", {"birth": TestEngine.births()[0], "start_ms": 0, "end_ms": day, "tithis": [15]})
        self.assertEqual((es, ps), (422, 422))

    def test_transits_by_domain(self):
        # Starlight's Transits by domain of life: the domain buttons, a domain's table (D-1's bhavas in other house systems,
        # the vargas' signs; each graha's stay and exact contacts, the gochara verdict, the lore pop-up) and "Coming up"
        import random
        rnd = random.Random(18)
        births = TestEngine.births()[:3] + random_births(1, 81)
        domains = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60, 81, 108, 144]
        for i, nb in enumerate(births):
            tb = dict(births[(i + 2) % len(births)], year=rnd.choice([2025, 2026, 2000]))
            s = rnd.choice([{}, {"house_type": 4}, {"house_type_graha": 3, "house_cusp_in_middle": False}, {"d9": 1}, {"nodes": "true"}])
            self.assertEqual(*both("POST", "/api/transit/domains", {"birth": tb, "natal": nb, "settings": s}))
            for d in rnd.sample(domains, 2) + [1]:
                body = {"birth": tb, "natal": nb, "settings": s, "division": d}
                self.assertEqual(*both("POST", "/api/transit/domain", body), body)
                self.assertEqual(*both("POST", "/api/transit/ahead", dict(body, years=rnd.choice([1, 2, 5]))), body)
        for bad in ({"division": 13}, {"division": 1, "years": 3}):
            (es, _), (ps, _) = both("POST", "/api/transit/ahead", {"birth": births[0], "natal": births[1], **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_moving_the_lagna(self):
        # "Change birthtime to move lagna to the next / previous sign", at a polar place too
        import random
        rnd = random.Random(19)
        polar = {"year": 1950, "month": 6, "day": 21, "hour_local": 12.0, "tz_east_hours": 1.0, "longitude_east": 18.0, "latitude": 69.6, "place": "Tromso"}
        for b in TestEngine.births()[:6] + random_births(4, 91) + [polar]:
            for fwd in (True, False):
                body = {"birth": b, "forward": fwd, "settings": rnd.choice([{}, {"ayanamsa": "LAHIRI"}, {"house_type": 4}])}
                self.assertEqual(*both("POST", "/api/chart/move_lagna", body), body)

    def test_the_users_special_points(self):
        # Settings > Special points in Key Info and the chart panes (a special lagna near a pole too), and a bhava chart's
        # houses from a graha's moment in each house system
        import random
        rnd = random.Random(4)
        polar = {"year": 1950, "month": 6, "day": 21, "hour_local": 12.0, "tz_east_hours": 1.0, "longitude_east": 18.0, "latitude": 69.6, "place": "Tromso"}
        for i, b in enumerate(TestEngine.births()[:4] + random_births(3, 5) + [polar]):
            for _ in range(4):
                s = {"special_point_on": rnd.random() < .7, "special_point_symbol": rnd.choice(["SP", "Ju9", "X"]), "special_point_offset": rnd.uniform(0, 359),
                     "special_point_after": rnd.random() < .5, "special_point_kind": rnd.choice(["planet", "sign", "midpoint", "saham"]),
                     "special_point_planet": rnd.randrange(10), "special_point_planet2": rnd.randrange(10), "special_point_sign": rnd.randrange(12),
                     "special_point_saham": rnd.randrange(36),
                     "special_lagna_on": rnd.random() < .7, "special_lagna_planet": rnd.randrange(1, 10), "special_lagna_speed": rnd.randrange(1, 25),
                     "special_lagna_nodes_reverse": rnd.random() < .5, "sunrise_definition": rnd.randrange(4)}
                if rnd.random() < .4:
                    s.update(bhava_ref=rnd.randrange(1, 10), house_type_graha=rnd.randrange(3, 11))
                d = rnd.choice([1, 9, 10, 3])
                self.assertEqual(*both("POST", "/api/key_info", {"birth": b, "settings": s, "division": d}, crash_ok=True), (i, s, d))
                spec = rnd.choice([{"kind": "bhava", "d": 1}, {"kind": "varga", "d": d}, {"kind": "bhava", "d": 9}])
                body = {"birth": b, "settings": s, "spec": spec, "view": rnd.choice(["standard", "special_lagna"])}
                self.assertEqual(*both("POST", "/api/panel", body, crash_ok=True), body)


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestChartViews(unittest.TestCase):
    """The Basics page (Key Info, Core Info, the amsa rulers, Houses, KP) and the list views beside the Python, under the
    settings that change them."""

    POLAR = {"year": 1950, "month": 6, "day": 21, "hour_local": 12.0, "tz_east_hours": 1.0, "longitude_east": 18.0, "latitude": 69.6, "place": "Tromso"}
    VARIANTS = [{}, {"ayanamsa": "LAHIRI", "nodes": "true", "sunrise_definition": 2}, {"ayanamsa": "TROPICAL", "sidereal_nakshatras_in_tropical": True},
                {"weekday_definition": 1, "mahakala_definition": 2, "kaala_day_night_separate": False, "house_type": 4, "house_cusp_in_middle": False},
                {"d9": 1, "d30": 1, "d150": 1, "d150_names": 1, "d60": 2, "chara_karakas": 3, "house_type": 0, "bhava_nodes_reversed": True},
                {"special_point_on": True, "special_lagna_on": True, "av_definition": 0, "house_type": 9, "house_type_graha": 6},
                {"ayanamsa": "RAMAN", "swisseph_202": True, "house_type": 2, "house_type_graha": 1, "sunrise_definition": 0}]

    def births(self, n, seed):
        return TestEngine.births() + random_births(n, seed) + [self.POLAR]

    def test_basics_and_amsa_rulers(self):
        import random
        rnd = random.Random(8)
        for i, b in enumerate(self.births(24, 61)):
            s = self.VARIANTS[i % len(self.VARIANTS)]
            body = {"birth": b, "settings": s, "name": rnd.choice(["", "Ramana"])}
            self.assertEqual(*both("POST", "/api/basics", body), body)
            for d in rnd.sample([9, 2, 3, 4, 7, 10, 12, 16, 20, 24, 27, 30, 40, 45, 60, 150], 5):
                body = {"birth": b, "settings": s, "division": d}
                self.assertEqual(*both("POST", "/api/amsa", body), body)
        for bad in ({"division": 5}, {"division": "x"}, {"name": 3}):
            (es, _), (ps, _) = both("POST", "/api/amsa", {"birth": self.POLAR, **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        # Chakras > Many Vargas: its twelve panels, or the divisions asked for
        from core_logic import varga_charts as V
        for i, b in enumerate(self.births(6, 63)):
            for divisions in (None, [], rnd.sample(V.DIVISIONS, 5)):
                body = {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)], "divisions": divisions}
                self.assertEqual(*both("POST", "/api/vargas", body), body)
        (es, _), (ps, _) = both("POST", "/api/vargas", {"birth": self.POLAR, "divisions": [13]})
        self.assertEqual((es, ps), (422, 422))
        # before sunrise on 1 January of year 1, the day before is out of Python's dates: its 500
        early = {"year": 1, "month": 1, "day": 1, "hour_local": 0.5, "tz_east_hours": 0.0, "longitude_east": 0.0, "latitude": 0.0}
        (es, _), (ps, _) = both("POST", "/api/basics", {"birth": early}, crash_ok=True)
        self.assertEqual((es, ps), (500, 500))

    def test_houses_and_kp(self):
        import random
        rnd = random.Random(12)
        for i, b in enumerate(self.births(20, 71)):
            s = dict(self.VARIANTS[i % len(self.VARIANTS)], house_type=rnd.randrange(11), house_type_graha=rnd.randrange(11),
                     house_cusp_in_middle=rnd.random() < .5, bhava_nodes_reversed=rnd.random() < .5)
            for route in ("/api/houses", "/api/kp"):
                body = {"birth": b, "settings": s, "ref": rnd.randrange(10)}
                self.assertEqual(*both("POST", route, body), body)
        (es, _), (ps, _) = both("POST", "/api/kp", {"birth": self.POLAR, "ref": 10})
        self.assertEqual((es, ps), (422, 422))

    def test_every_table(self):
        # every Key Info mode and Strengths list (GET /api/tables), the avasthas in each varga, the aspect evaluation's
        # options with a natal chart
        import random
        from core_logic import varga_charts as V
        from server import tables
        rnd = random.Random(14)
        self.assertEqual(*both("GET", "/api/tables"))
        views = sorted(tables.VIEWS)
        extra = [{"pushkara_patel": True, "mrityu_second_table": True, "mrityu_location": 0, "combustion_classical": False, "combustion_by_motion": False},
                 {"avastha_compound": False, "nodal_parasara": False, "moolatrikona_bphs": False, "mrityu_location": 1, "swarudha": 3}]
        births = self.births(10, 81)
        for i, b in enumerate(births):
            for view in views:
                s = rnd.choice(self.VARIANTS + extra)
                body = {"birth": b, "settings": s, "view": view, "varga": rnd.choice(V.DIVISIONS) if view in tables.VARGA_VIEWS else 1}
                self.assertEqual(*both("POST", "/api/table", body), body)
        for _ in range(40):
            b, natal = rnd.choice(births), rnd.choice(births)
            options = {"aspecting_varga": rnd.choice(V.DIVISIONS), "aspected_varga": rnd.choice([1, 1, 9, 10]), "aspecting_natal": rnd.random() < .5,
                       "aspected_natal": rnd.random() < .5, "natal": natal if rnd.random() < .7 else None}
            body = {"birth": b, "settings": rnd.choice(self.VARIANTS), "view": "aspects", "options": {k: v for k, v in options.items() if rnd.random() < .8}}
            self.assertEqual(*both("POST", "/api/table", body), body)
        for bad in ({"view": "nope"}, {"view": "rasis", "varga": 13}, {"view": "aspects", "options": {"x": 1}}, {"view": "aspects", "options": [1]}):
            (es, _), (ps, _) = both("POST", "/api/table", {"birth": self.POLAR, **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        (es, _), (ps, _) = both("POST", "/api/table", {"birth": self.POLAR, "view": "aspects", "options": {"natal": {"year": 1}}}, crash_ok=True)
        self.assertEqual((es, ps), (500, 500))

    def test_jamakkol(self):
        # the moment of the question at any hour (past midnight after DST too), as a rasi chart and by the houses from the lagna
        import random
        rnd = random.Random(15)
        for i, b in enumerate(self.births(16, 91)):
            for kind in ("rasi", "bhava"):
                b2 = dict(b, hour_local=rnd.choice([b["hour_local"], rnd.uniform(0, 24), 5.99, 6.0, 17.99, 18.0, 24.5]))
                s = dict(self.VARIANTS[i % len(self.VARIANTS)], bhava_ref=rnd.randrange(10), house_type=rnd.randrange(11))
                body = {"birth": b2, "settings": s, "kind": kind}
                self.assertEqual(*both("POST", "/api/jamakkol", body), body)
        for bad in ({"kind": "x"}, {"settings": {"bhava_ref": 99}, "kind": "bhava"}):
            (es, _), (ps, _) = both("POST", "/api/jamakkol", {"birth": self.POLAR, **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_chakras(self):
        # every wheel, each set of bodies in any varga, the base point or star, a Tajaka chart's base; the special points
        import random
        from core_logic import varga_charts as V
        from server import chakras
        rnd = random.Random(16)
        births = self.births(12, 101)
        sets = ["planets", "yogini", "trisphuta", "upagrahas", "lagnas", "sahams"]
        for i, b in enumerate(births):
            natal = rnd.choice(births)
            for _ in range(3):
                o = {"show": rnd.sample(sets, rnd.randrange(0, 4)), "planet_varga": rnd.choice(V.DIVISIONS), "base_division": rnd.choice([1, 9, 10]),
                     "base_point": rnd.choice([None, None, 0, 2, 5, 11]), "base_star": rnd.choice([None, None, None, 0, 13, 27]), "chart_kind": rnd.choice([None, 0, 1, 2])}
                body = {"birth": b, "natal": natal, "settings": self.VARIANTS[i % len(self.VARIANTS)],
                        "options": {k: v for k, v in o.items() if rnd.random() < .8}}
                self.assertEqual(*both("POST", "/api/chakras", body), body)
            for kind in ("tara", "special_nakshatra", "tithi", "house", "planet"):
                body = {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)], "kind": kind, "value": rnd.randrange(36 if kind == "tithi" else 9),
                        "division": rnd.choice(V.DIVISIONS), "point": rnd.choice(chakras.HOUSE_POINTS), "star": rnd.choice([None, "Aswi", "Reva", "x"])}
                self.assertEqual(*both("POST", "/api/chakras/special_point", body), body)
        for bad in ({"options": {"show": ["x"]}}, {"options": {"base_star": 28}}, {"options": None}, {"natal": {"year": 1}}):
            (es, _), (ps, _) = both("POST", "/api/chakras", {"birth": self.POLAR, "natal": self.POLAR, **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        (es, _), (ps, _) = both("POST", "/api/chakras/special_point", {"birth": self.POLAR, "kind": "tara", "value": 20}, crash_ok=True)
        self.assertEqual((es, ps), (500, 500))

    def test_seeds(self):
        for i, b in enumerate(self.births(20, 111)):
            body = {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)], "pada_houses": i % 2 == 0}
            self.assertEqual(*both("POST", "/api/seeds", body), body)

    def test_matching_scores(self):
        # the Horoscope Matching Score from a chart's Moon, the 36 x 36 table, and every pair of padas' Ashta Kuta
        import random
        rnd = random.Random(17)
        self.assertEqual(*both("GET", "/api/matching/matrix"))
        for i, b in enumerate(self.births(10, 121)):
            body = {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)], "bride": i % 2 == 0, "nakshatra": rnd.randrange(27), "pada": rnd.randrange(4)}
            self.assertEqual(*both("POST", "/api/matching", body), body)
        for bn in range(27):
            for gn in range(27):
                body = {"bride_nakshatra": bn, "bride_pada": rnd.randrange(4), "groom_nakshatra": gn, "groom_pada": rnd.randrange(4)}
                self.assertEqual(*both("POST", "/api/matching/detail", body), body)
        for bad in ({"bride_pada": 4}, {"groom_nakshatra": -1}, {"bride_nakshatra": "x"}):
            (es, _), (ps, _) = both("POST", "/api/matching/detail", bad)
            self.assertEqual((es, ps), (422, 422), bad)

    def test_matching_compare(self):
        # two charts compared: the Ashta Kuta with Kuja dosha by the bhavas, the areas, the grid, the cross aspects, the
        # factors and the marriage dasas (the running periods by this computer's clock, as datetime.now() reads it)
        import random
        rnd = random.Random(23)
        births = self.births(10, 191)
        extra = [{"aspect_parasara": False, "aspect_full": 60, "chara_karakas": 1, "house_type": 4, "arudha_nodes": False, "d9": 1}]
        for i in range(14):
            body = {"bride": rnd.choice(births), "groom": rnd.choice(births), "settings": (self.VARIANTS + extra)[i % (len(self.VARIANTS) + 1)],
                    "bride_name": rnd.choice(["Bride", "Sita"]), "groom_name": rnd.choice(["Groom", "Rama"])}
            (es, eb), (ps, pb) = both("POST", "/api/matching/compare", body, crash_ok=True)
            self.assertEqual(es, ps, body)
            if ps != 500:
                self.assertEqual(eb, pb, body)
        for bad in ({}, {"bride": self.POLAR}, {"bride": self.POLAR, "groom": {"year": 1}}):
            (es, _), (ps, _) = both("POST", "/api/matching/compare", bad)
            self.assertEqual((es, ps), (422, 422), bad)

    def test_graha_insights(self):
        # Starlight's Planets tab in any varga (a division outside the list is the Python's 500 too)
        import random
        from core_logic import varga_charts as V
        rnd = random.Random(18)
        extra = [{"aspect_parasara": False, "aspect_full": 60, "pushkara_patel": True, "longevity_orbs": True, "mrityu_location": 0}]
        for i, b in enumerate(self.births(14, 131)):
            for d in (1, rnd.choice(V.DIVISIONS)):
                body = {"birth": b, "settings": (self.VARIANTS + extra)[i % (len(self.VARIANTS) + 1)], "division": d}
                self.assertEqual(*both("POST", "/api/graha_insights", body), body)
        (es, _), (ps, _) = both("POST", "/api/graha_insights", {"birth": self.POLAR, "division": 13}, crash_ok=True)
        self.assertEqual((es, ps), (500, 500))
        (es, _), (ps, _) = both("POST", "/api/graha_insights", {"birth": self.POLAR, "division": 145})
        self.assertEqual((es, ps), (422, 422))

    def test_lore(self):
        # every nakshatra, graha, rashi and bhava pop-up (a number with leading zeros too); out of range, the 422s
        for n in range(1, 28):
            self.assertEqual(*both("GET", "/api/lore/nakshatra/%d" % n), n)
        for ab in ("Su", "Mo", "Ma", "Me", "Ju", "Ve", "Sa", "Ra", "Ke"):
            self.assertEqual(*both("GET", "/api/lore/graha/" + ab), ab)
        for n in range(1, 13):
            self.assertEqual(*both("GET", "/api/lore/rashi/%d" % n), n)
            self.assertEqual(*both("GET", "/api/lore/bhava/%d" % n), n)
        self.assertEqual(*both("GET", "/api/lore/nakshatra/005"))
        for path in ("/api/lore/nakshatra/0", "/api/lore/nakshatra/28", "/api/lore/graha/Ur", "/api/lore/rashi/13", "/api/lore/bhava/0"):
            (es, _), (ps, _) = both("GET", path)
            self.assertEqual((es, ps), (422, 422), path)
        self.assertIsNone(engine.ENGINE.handle("GET", "/api/lore/rashi/+5", "", b""))     # pydantic's other ways of writing a number: the Python's

    def test_chart_pane_commands(self):
        # a chart pane's menu on every kind of chart: the highlights, relationships, when a body changes sign, marana karaka
        # sthana, Pachakadi, and the chart copied as text (South, North, East and all three)
        import random
        from core_logic import varga_charts as V
        rnd = random.Random(19)
        kinds = {"highlight": ["argala", "virodhargala", "rasi_drishti_of_rasi", "graha_drishti", "rasi_drishti", "owned", "moolatrikona", "exalted", "debilitated", None],
                 "relationships": ["permanent", "temporary", "compound", None], "when": [None], "marana": [None], "pachakadi": [None],
                 "text": ["south", "north", "east", "all", None]}
        specs = [{"kind": "varga", "d": d} for d in V.DIVISIONS] + [{"kind": "bhava", "d": 1}, {"kind": "bhava", "d": 9}, {"kind": "custom", "d": 7, "cyclic": True},
                                                                   {"kind": "sub", "m": 9, "n": 9}, {"kind": "varga", "d": 13}]
        for i, b in enumerate(self.births(8, 151)):
            s = dict(self.VARIANTS[i % len(self.VARIANTS)], bhava_ref=rnd.randrange(10), house_type=rnd.choice([0, 1, 3, 4]))
            for question, ks in kinds.items():
                for kind in ks:
                    body = {"birth": b, "settings": s, "spec": rnd.choice(specs), "question": question, "kind": kind,
                            "planet": rnd.choice([None, 0, 1, 5, 7, 8, 9]), "rasi": rnd.choice([None, 0, 4, 11])}
                    if question == "pachakadi" and rnd.random() < .5:
                        body["planet"] = None if rnd.random() < .5 else rnd.randrange(1, 8)
                    (es, eb), (ps, pb) = both("POST", "/api/chart/ask", body, crash_ok=True)
                    self.assertEqual(es, ps, body)
                    if ps != 500:
                        self.assertEqual(eb, pb, body)
        # Pachakadi reads each graha's own sign (Saturn and a rasi's too)
        b = TestEngine.births()[0]
        for extra in ({"planet": 7}, {"rasi": 3}):
            (es, eb), (ps, pb) = both("POST", "/api/chart/ask", {"birth": b, "question": "pachakadi", **extra})
            self.assertEqual((es, eb), (200, pb), extra)
        for route, body in (("/api/chart/ask", {"question": "text", "spec": None}), ("/api/panel", {"spec": None}), ("/api/chart/ask", {"question": "x"})):
            (es, _), (ps, _) = both("POST", route, {"birth": b, **body})
            self.assertEqual((es, ps), (422, 422), (route, body))

    def test_bhava_reading(self):
        # each bhava read for the chart, from the lagna and from a graha, in each house system
        import random
        rnd = random.Random(20)
        for i, b in enumerate(self.births(8, 161)):
            for house in range(1, 13):
                s = dict(self.VARIANTS[i % len(self.VARIANTS)], house_type=rnd.choice([0, 1, 2, 3, 4, 9]), house_type_graha=rnd.choice([0, 1, 3, 6]),
                         house_cusp_in_middle=rnd.random() < .5, aspect_full=rnd.choice([60, 100]), bhava_nodes_reversed=rnd.random() < .5)
                body = {"birth": b, "settings": s, "house": house, "ref": rnd.choice([0, 0, 0, rnd.randrange(1, 10)])}
                self.assertEqual(*both("POST", "/api/lore/bhava_reading", body), body)
        for bad in ({"house": 0}, {"house": 13}, {"ref": 10}):
            (es, _), (ps, _) = both("POST", "/api/lore/bhava_reading", {"birth": self.POLAR, **bad})
            self.assertEqual((es, ps), (422, 422), bad)

    def test_report(self):
        # Copy basic and complete calculations: every part of the text, with a place line or without, any chart's name
        import random
        rnd = random.Random(21)
        extra = [{"kalachakra_method": 2, "kalachakra_rohini_leo": False, "moola_lagna": False, "sudasa_ad": 1, "year_definition": 1, "narayana_varga": 9}]
        for i, b in enumerate(self.births(8, 171)):
            for complete in (False, True):
                body = {"birth": b, "settings": (self.VARIANTS + extra)[(i + complete) % (len(self.VARIANTS) + 1)], "complete": complete,
                        "name": rnd.choice(["", "Ramana Maharshi"]), "title": rnd.choice(["Natal Chart", "Rasi"]), "place": rnd.choice(["", "Tiruchuli, India"])}
                self.assertEqual(*both("POST", "/api/report", body), body)

    def test_astrocartography(self):
        # the signs and lines; the bhava bands of the Lagna and of a graha in the equal and quadrant systems, the cusp in
        # the middle or not; the charts it refuses
        import random
        rnd = random.Random(22)
        for i, b in enumerate(self.births(4, 181)):
            for of, system in ((None, None), ("Lagna", None), ("Lagna", rnd.choice([0, 1, 2, 4, 7])), (rnd.choice(["Sun", "Moon", "Saturn", "Ketu"]), None),
                               (rnd.choice(["Mars", "Jupiter"]), rnd.choice([0, 2])), (rnd.choice(["Venus", "Mercury", "Rahu"]), rnd.choice([3, 4, 6, 9, 10]))):
                s = {"house_cusp_in_middle": rnd.random() < .5, "ayanamsa": rnd.choice(["LAHIRI", "PUSHYA_PAKSHA", "TROPICAL"])}
                body = {"birth": b, "settings": s, "bhava_of": of, "bhava_system": system}
                (es, eb), (ps, pb) = both("POST", "/api/astrocartography", body, crash_ok=True)
                self.assertEqual(es, ps, body)
                if ps != 500:
                    self.assertEqual(eb, pb, body)
        b = TestEngine.births()[0]
        for bad in ({"settings": {"topocentric": True}}, {"birth": {**b, "adjust": {"arc": 3.0}}}, {"bhava_of": "Uranus"}, {"bhava_system": 11}):
            (es, _), (ps, _) = both("POST", "/api/astrocartography", {"birth": b, **bad})
            self.assertEqual((es, ps), (422, 422), bad)
        self.assertEqual(*both("POST", "/api/astrocartography", {"birth": {**b, "adjust": {"muntha": 33.0}}}))     # a Tajaka chart's Muntha moves nothing

    def test_rodden_library(self):
        # the list (the Python's sent gzipped) and charts by id; one that isn't there, an id past SQLite's integers
        (es, eb), (ps, pb) = both("GET", "/api/rodden")
        self.assertEqual((es, eb), (ps, pb))
        for row in eb[:: max(1, len(eb) // 25)]:
            self.assertEqual(*both("GET", "/api/rodden/%d" % row[0]), row[0])
        for path, status in (("/api/rodden/999999999", 404), ("/api/rodden/9223372036854775808", 422)):
            (es, _), (ps, _) = both("GET", path)
            self.assertEqual((es, ps), (status, status), path)
        self.assertIsNone(engine.ENGINE.handle("GET", "/api/rodden/+1", "", b""))

    def test_preferences_ini(self):
        # export with any settings, and the exported text read back; lines written in other ways (signs, underscores,
        # spaces, nan, duplicate keys, other line breaks, a per-dasa value)
        import random
        rnd = random.Random(24)
        for i in range(12):
            s = dict(rnd.choice(self.VARIANTS), aspect_full=rnd.choice([60, 100]), year_length=rnd.choice([365.25, 360.0, 365.2425]),
                     special_point_symbol=rnd.choice(["SP", "X"]), nodes=rnd.choice(["mean", "true"]), pushkara_patel=rnd.random() < .5)
            (es, eb), (ps, pb) = both("POST", "/api/ini/export", {"settings": s})
            self.assertEqual((es, eb), (ps, pb), s)
            self.assertEqual(*both("POST", "/api/ini/parse", {"content": eb["content"]}), s)
        self.assertEqual(*both("POST", "/api/ini/export", {}))
        lines = ["UserSelectedAyanamsa=1", " D9Preference = 2 ", "HoraPreference=+3", "D3Preference=1_0", "D10Preference=0_3", "YearLength=0 365.5",
                 "YearDefinition=1 3", "YearDefinition=0 7", "YearLength=0 360.5\x1f2", "AspectValueMax=60.5", "AspectValueMax=nan", "TrueNodes=1", "PushkaraBhagaJP=0",
                 "CustomStarCode=,alTau", "SpecialPointPlanetIndex=3", "SpecialPointPlanetIndex1=5", "Unknown=1", "noequals", "MunthaPreference=9",
                 "SunriseDefinition=99999999999999999999", "DeltaFromUserSelectedAyanamsa=0.5", "UserSelectedAyanamsa=0017", "HouseTypeWanted=4"]
        for _ in range(30):
            text = rnd.choice(["\n", "\r\n", "\r", "\x0c", " "]).join(rnd.sample(lines, rnd.randrange(1, len(lines))))
            self.assertEqual(*both("POST", "/api/ini/parse", {"content": text}), text)
        for text in ("YearLength=0 nan", "YearLength=0 nan\nYearLength=0 365.5", "AspectValueMax=inf"):
            (es, eb), (ps, pb) = both("POST", "/api/ini/parse", {"content": text}, crash_ok=True)
            self.assertEqual(es, ps, text)
            if ps != 500:
                self.assertEqual(eb, pb, text)
        for bad in ({}, {"content": 3}):
            (es, _), (ps, _) = both("POST", "/api/ini/parse", bad)
            self.assertEqual((es, ps), (422, 422), bad)

    def test_surya_siddhanta_pages(self):
        # every kind of page in the Surya Siddhanta model (its own positions, lagna, houses and sunrise, found by the time
        # search on its lagna and Sun) and with its ayanamsa under the modern model; a place past the polar circle, where the
        # model has no sunrise (both refuse, with the same status); the tip of the disc for the user's special lagna, the
        # model's own discs or the drik distance (_engine_fixes)
        import random
        rnd = random.Random(37)
        for i, b in enumerate(TestEngine.births()[:2] + [self.POLAR]):
            for s in ({"siddhanta": 1}, {"siddhanta": 1, "ayanamsa": "SSS", "sunrise_definition": 2}, {"ayanamsa": "SSS", "house_type": 4},
                      {"siddhanta": 1, "sunrise_definition": 1, "sss_discs": 1}):
                y = b["year"] + rnd.randrange(1, 40)
                when = {"year": y, "month": rnd.randint(1, 12), "day": rnd.randint(1, 28), "hour_local": 10.0, "tz_east_hours": b["tz_east_hours"]}
                reqs = [("/api/chart", {"birth": b, "settings": s}),
                        ("/api/panel", {"birth": b, "settings": s, "spec": {"kind": "varga", "d": rnd.choice([1, 9, 10])}}),
                        ("/api/key_info", {"birth": b, "settings": s, "division": rnd.choice([1, 9, 60])}),
                        ("/api/strengths", {"birth": b, "settings": s}),
                        ("/api/dasa", {"birth": b, "settings": s, "key": rnd.choice(["vimsottari_dasa", "narayana_dasa_of_d_1_chart"]), "path": [1]}),
                        ("/api/basics", {"birth": b, "settings": s}),
                        ("/api/report", {"birth": b, "settings": s, "kind": "complete"}),
                        ("/api/table", {"birth": b, "settings": s, "view": rnd.choice(["rasis", "sahams", "kakshyas"])}),
                        ("/api/longevity", {"birth": b, "settings": s}),
                        ("/api/panchanga", {"birth": b, "settings": s, "year": y, "month": rnd.randint(1, 12)}),
                        ("/api/muhurta/day", {"birth": b, "settings": s, "date": {"year": y, "month": 3, "day": 5}}),
                        ("/api/modes/tajaka", {"birth": b, "settings": s, "year": y, "month": rnd.choice([0, 4])}),
                        ("/api/modes/tithi_pravesha", {"birth": b, "settings": s, "year": y}),
                        ("/api/modes/progression", {"birth": b, "settings": s, "kind": rnd.choice(["solar", "nakshatra", "bhrigu"]), "when": when}),
                        ("/api/traditions", {"birth": b, "settings": s, "part": "lalkitab"}),
                        ("/api/graha_insights", {"birth": b, "settings": s})]
                if i == 0:
                    reqs.append(("/api/timeline", {"birth": b, "settings": s, "year": y}))
                if b is self.POLAR and s.get("siddhanta"):     # the Python's model is slow there; test_the_day_pages_answer_everywhere has the rest
                    reqs = [r for r in reqs if r[0] in ("/api/chart", "/api/strengths", "/api/panchanga", "/api/muhurta/day")]
                for route, body in reqs:
                    (es, eb), (ps, pb) = both("POST", route, body, crash_ok=True)
                    self.assertEqual(es, ps, (route, s, b.get("place")))
                    if ps == 200:
                        self.assertEqual(eb, pb, (route, s, b.get("place")))

    def test_the_day_pages_answer_everywhere(self):
        # the Panchanga, Muhurta day, Calendar and festival pages under both models and the sunrise by the centre or the tip
        # of the disc, from the equator past both polar circles: every one answers, and none has a moonrise
        places = {"Bangalore": (77.59, 12.97, 5.5), "Tromso": (18.95, 69.65, 1.0), "Svalbard": (15.6, 78.2, 1.0), "McMurdo": (166.7, -77.8, 12.0)}
        for (name, (lon, lat, tz)), sidd, sd in itertools.product(places.items(), (0, 1), (0, 2)):
            s = {"siddhanta": sidd, "sunrise_definition": sd}
            for m in (6, 12):
                b = {"year": 2025, "month": m, "day": 21, "hour_local": 12.0, "tz_east_hours": tz, "longitude_east": lon, "latitude": lat, "place": name}
                reqs = [("/api/panchanga", {"birth": b, "settings": s, "days": 2}), ("/api/muhurta/day", {"birth": b, "settings": s}),
                        ("/api/basics", {"birth": b, "settings": dict(s, special_lagna_on=True)})]
                reqs += [("/api/panchanga/text", {"birth": b, "settings": s, "kind": k, "year": 2025, "month": m, "day": 20, "days": 2}) for k in ("panchanga", "dp")]
                if m == 6 and sd == 0:
                    reqs += [("/api/timeline", {"birth": b, "settings": s, "year": 2025}), ("/api/festivals", {"birth": b, "settings": s})]
                for route, body in reqs:
                    status, text = engine.ENGINE.handle("POST", route, "", json.dumps(body).encode())
                    self.assertEqual(status, 200, (route, name, s, m, text[:200]))
                    self.assertNotIn(b"oonrise at", text)
                    if route == "/api/muhurta/day":
                        day = json.loads(text)
                        self.assertNotIn("moonrise", day)
                        if sidd:     # the model's sunrise on the day asked for, its sunset within the day (was days or a month off)
                            self.assertTrue(day["sunrise"].startswith("2025-%02d-21" % m) and day["sunrise"] < day["sunset"] < day["next_sunrise"], day)
                    if body.get("kind") == "dp":     # every column, the rising signs too (the header ends with a tab)
                        lines = json.loads(text)["text"].split("\n")
                        self.assertEqual([len(ln.split("\t")) for ln in lines[1:]], [len(lines[0].split("\t")) - 1] * 2)

    def test_mundane_databases(self):
        # each set as the Research tab is sent it (the Python's gzipped), one that isn't there, the Overview's cards
        from server import mundane_data
        for name in (*mundane_data.SETS, "nope"):
            (es, eb), (ps, pb) = both("GET", "/api/mundane/data/%s" % name)
            self.assertEqual((es, eb), (ps, pb), name)
        self.assertEqual(*both("GET", "/api/mundane/summary"))
        # patterns: the events' factors and the control sample drawn with Python's random.Random; selections of every
        # size, repeated and unknown ids, a span under a year (widened), past the cap, other settings; bodies pydantic refuses
        import random
        ids = sorted(mundane_data._index())
        rnd = random.Random(31)
        cases = [rnd.sample(ids, n) for n in (1, 2, 30, 400)] + [[ids[0]] * 3 + ["nope"], rnd.sample(ids, 5003), []]
        same_day = [i for i in ids if i.startswith("sp-")][:2]
        for k, sel in enumerate(cases + [same_day]):
            body = {"ids": sel, "settings": dict(self.VARIANTS[k % len(self.VARIANTS)], topocentric=k % 2 == 1)}
            (es, eb), (ps, pb) = both("POST", "/api/mundane/patterns", body)
            self.assertEqual((es, eb), (ps, pb), len(sel))
        for bad in ({}, {"ids": "x"}, {"ids": [1]}, {"ids": ["x"] * 20001}, {"ids": [], "settings": 3}):
            (es, _), (ps, _) = both("POST", "/api/mundane/patterns", bad)
            self.assertEqual((es, ps), (422, 422), str(bad)[:40])

    def test_traditions(self):
        # every sub tab, both clocks pinned to one moment (the progressions, returns, ages, time lords and numerology's
        # year run to "now"); every house system, either sex, names, both numerologies; a system it lacks, a year before
        # the common era; bodies pydantic refuses
        import random
        from datetime import datetime
        from server import traditions
        rnd = random.Random(29)
        births = self.births(6, 211) + [dict(self.POLAR, year=-500, month=3, day=2)]
        for at in (1796000000, 1514764800 + 86400 * 400 + 3723):
            class Pinned(datetime):
                @classmethod
                def now(cls, tz=None):
                    return datetime.fromtimestamp(at, tz)
            engine.ENGINE.pin_clock(at)
            try:
                with mock.patch.object(traditions, "datetime", Pinned):
                    traditions._part.cache_clear()
                    for i, b in enumerate(births):
                        for part in traditions.PARTS:
                            body = {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)], "part": part,
                                    "house_system": rnd.choice(traditions.HOUSE_SYSTEMS), "male": rnd.random() < .5,
                                    "person": rnd.choice(["", "Rama", "Sita Devi", "Ñandú Ō"]), "chaldean": rnd.random() < .5}
                            (es, eb), (ps, pb) = both("POST", "/api/traditions", body, crash_ok=True)
                            self.assertEqual(es, ps, (part, b))
                            if ps != 500:
                                self.assertEqual(eb, pb, (part, b))
            finally:
                engine.ENGINE.pin_clock(None)
                traditions._part.cache_clear()
        b = births[0]
        for body, status in (({"birth": b, "part": "western", "house_system": "nope"}, 422), ({"birth": b, "part": "tarot"}, 422),
                             ({"birth": b, "part": "numerology", "person": "x" * 121}, 422), ({"birth": b, "part": "iching", "male": "maybe"}, 422),
                             ({"part": "iching"}, 422)):
            (es, eb), (ps, pb) = both("POST", "/api/traditions", body)
            self.assertEqual((es, ps), (status, status), body)
        self.assertEqual(*both("POST", "/api/traditions", {"birth": b, "part": "western", "house_system": "nope"}))

    def test_remedies_and_reference_pages(self):
        for path in ("/api/remedies/topics", "/api/calculations/topics", "/api/colors"):
            self.assertEqual(*both("GET", path), path)
        # the birth conditions of BPHS 85-96 on births near an amavasya, a sankranti, a gandanta or an eclipse too
        near = [{"year": 2024, "month": 4, "day": 8, "hour_local": h, "tz_east_hours": -5.0, "longitude_east": -96.8, "latitude": 32.8} for h in (10.0, 13.5)]
        near += [{"year": 2025, "month": 1, "day": 14, "hour_local": 8.8, "tz_east_hours": 5.5, "longitude_east": 77.2, "latitude": 28.6}]
        for i, b in enumerate(self.births(20, 141) + near):
            body = {"birth": b, "settings": self.VARIANTS[i % len(self.VARIANTS)]}
            self.assertEqual(*both("POST", "/api/remedies/chart", body), body)


def _local_hours(ts: int) -> dict:
    """A UTC-like count of local seconds as the zone form sends it: date and decimal hours (whole minutes)."""
    import datetime as dt
    t = dt.datetime(1970, 1, 1) + dt.timedelta(seconds=ts - ts % 60)
    return {"year": t.year, "month": t.month, "day": t.day, "hour": t.hour + t.minute / 60.0}


@unittest.skipUnless(HAVE, "the Rust engine is not built (./start.sh builds it)")
class TestPlaces(unittest.TestCase):
    """The birth form's place search and zones, and moving a chart's clock, beside the Python."""

    @classmethod
    def setUpClass(cls):
        from server import places
        if not os.path.isfile(places._DB):
            raise unittest.SkipTest("no databases/places.db (start.sh builds it)")
        import sqlite3
        cls.con = sqlite3.connect(places._DB)

    def same(self, method, path, body=None, query="", whole=True):
        (es, ej), (ps, pj) = both(method, path, body, query, crash_ok=not whole)
        if whole or ps == 200:
            self.assertEqual((es, ej), (ps, pj), (path, query, body))
        else:
            self.assertEqual(es, ps, (path, query, body))
        return pj

    def test_countries_and_states(self):
        codes = [c["code"] for c in self.same("GET", "/api/countries")]
        self.assertGreater(len(codes), 100)
        for c in codes + ["", "  in ", "zz", "In"]:
            self.same("GET", "/api/states", query=urllib.parse.urlencode({"country": c}))
        self.same("GET", "/api/states", whole=False)

    def test_search(self):
        import random
        rnd = random.Random(3)
        names = [r[0] for r in self.con.execute("SELECT name FROM places ORDER BY geonameid")]
        states = list(self.con.execute("SELECT DISTINCT country_iso2, admin1_code FROM places WHERE admin1_code != '' ORDER BY 1, 2"))
        prefixes = {n[:rnd.randint(2, max(2, min(7, len(n))))] for n in rnd.sample(names, 260)}
        prefixes |= {"a", "ne", "New ", "san j", "  bang  ", "%", "_a", "zz", "Zür", "São", "Мос", "o'", "St. ", "a+b", "%e0%a4"}
        for q in sorted(prefixes):
            params = {"q": q}
            roll = rnd.random()
            if roll < 0.3:
                params["country"] = rnd.choice(["IN", "US", "de", " gb ", "ZZ"])
            elif roll < 0.5:
                cc, st = rnd.choice(states)
                params.update(country=cc, state=st)
            if rnd.random() < 0.25:
                params["limit"] = rnd.choice([1, 5, 100, 0, 500, -3])
            self.same("GET", "/api/places", query=urllib.parse.urlencode(params))
        for qs in ("", "limit=5", "q=ab&limit=abc", "q=ban+ga&limit=3", "q=%E0%A4%95%E0%A5%8B", "q=del&q=mum", "q=a%zzb"):
            self.same("GET", "/api/places", query=qs, whole=False)

    def test_zones_around_their_changes(self):
        import random
        from zoneinfo import _zoneinfo as pure
        from server import ZONEINFO
        rnd = random.Random(11)
        zones = [r[0] for r in self.con.execute("SELECT DISTINCT timezone FROM places WHERE timezone != '' ORDER BY 1")]
        self.assertGreater(len(zones), 300)
        fixed = [(1, 1, 1, 0.0), (1850, 1, 1, 0.0), (1945, 8, 1, 3.5), (1990, 5, 17, 14.5), (2024, 3, 10, 2.5), (2024, 11, 3, 1.5),
                 (2024, 3, 31, 2.5), (2024, 10, 27, 2.5), (2037, 7, 1, 12.0), (2100, 3, 28, 2.25), (2500, 10, 31, 1.0), (9999, 12, 31, 23.99)]
        for z in zones:
            with open(os.path.join(ZONEINFO, z), "rb") as f:
                zi = pure.ZoneInfo.from_file(f)
            whens = [dict(zip(("year", "month", "day", "hour"), d)) for d in fixed]
            n = len(zi._trans_utc)
            for i in sorted(rnd.sample(range(n), min(n, 5))) if n else []:
                before = zi._ttinfos[i - 1].utcoff if i else zi._tti_before.utcoff
                after = zi._ttinfos[i].utcoff
                for off in {int(before.total_seconds()), int(after.total_seconds())}:
                    for d in (-5400, -1800, 0, 1800, 5400):
                        whens.append(_local_hours(zi._trans_utc[i] + off + d))
            for w in whens:
                self.same("POST", "/api/zone", {"place": {"timezone": z, "tz_standard": 1.0}, **w})

    def test_zone_requests(self):
        at = {"year": 1990, "month": 5, "day": 17, "hour": 14.5}
        for place in ({"timezone": "Asia/Kolkata"}, {"timezone": " Asia/Kolkata "}, {"timezone": "", "tz_standard": 5.5},
                      {"timezone": None, "tz_standard": "5.5"}, {"tz_standard": "abc"}, {"tz_standard": None}, {"tz_standard": [1]},
                      {"tz_standard": True}, {}, {"timezone": "Asia/Nowhere", "tz_standard": -3}, {"timezone": "../etc/passwd"},
                      {"timezone": "/etc/localtime"}, {"timezone": "America"}, {"timezone": "zone.tab"}, {"timezone": "VERSION"},
                      {"timezone": "a//b"}, {"timezone": "Etc/GMT+5"}, {"timezone": "UTC"}, {"timezone": 0, "tz_standard": 2},
                      {"timezone": 5}, {"timezone": ["x"]}, {"timezone": "Asia/Kol\u0000kata", "tz_standard": 1}):
            self.same("POST", "/api/zone", {"place": place, **at}, whole=place.get("timezone") not in (5, ["x"], "America"))
        for w in ({"month": 13}, {"day": 30, "month": 2}, {"hour": 24.5}, {"hour": -0.5}, {"hour": 23.999}, {"year": 0}, {"year": 10000},
                  {"hour": "7.25"}, {"year": "1990"}, {"year": 1990.5}, {"hour": None}):
            self.same("POST", "/api/zone", {"place": {"timezone": "Europe/London"}, **{**at, **w}}, whole=False)
        self.same("POST", "/api/zone", {"place": "Delhi", **at}, whole=False)

    def test_moving_the_clock(self):
        import random
        rnd = random.Random(5)
        for b in TestEngine.births():
            for zone in (5.5, -8.0, 0.0, 14.0, -14.5):
                self.same("POST", "/api/timezone", {"birth": b, "zone": zone}, whole=False)
            for _ in range(6):
                body = {"birth": b, "seconds": rnd.choice([0, 1, -1, 60, 3600.5, -86400 * 365.25, 1e-7, 86400 * 30])}
                if rnd.random() < 0.5:
                    body["months"] = rnd.choice([1, -1, 12, -12, 13, 1200, -24000])
                self.same("POST", "/api/step", body, whole=False)
        self.same("POST", "/api/step", {"birth": {**TestEngine.births()[0], "year": 9999, "month": 12, "day": 31}, "months": 1}, whole=False)
        self.same("POST", "/api/step", {"birth": TestEngine.births()[0], "settings": {"ayanamsa": "NOPE"}}, whole=False)
        # a mode's moved chart (its adjust validated, then left behind), and the transit mode, which keeps it as pydantic
        # dumps it; adjusts pydantic refuses
        b0 = TestEngine.births()[1]
        when = {"year": 2010, "month": 4, "day": 9, "hour_local": 7.5, "tz_east_hours": 5.5}
        for a in ({"arc": 12.5}, {"lons": {"Sun": 10, "Moon": "45.5"}, "lagna": 3}, {"base": dict(b0, year=1900), "arc": -3.25}, {},
                  {"muntha": 100.0, "muntha_signs": [1, 2, "3"]}, {"arc": "x"}, {"lons": [1]}, {"base": 5}, {"muntha_signs": "abc"}):
            b = dict(b0, adjust=a)
            for path, body in (("/api/step", {"birth": b, "seconds": 3600}), ("/api/step", {"birth": b, "months": 13}),
                               ("/api/timezone", {"birth": b, "zone": -4}), ("/api/modes/transit", {"birth": b, "when": when})):
                self.same("POST", path, body, whole=False)


if __name__ == "__main__":
    unittest.main()
