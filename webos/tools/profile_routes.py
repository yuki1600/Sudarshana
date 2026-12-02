"""Where the time goes: the main /api routes timed in-process on sample charts, each first answer (the routes cache by
request, so a second ask is free), with the app's own settings. PLATFORM_PLAN.md section 11 keeps the results; the port
starts where the time is (section 8).

    .venv/bin/python tools/profile_routes.py            # every route, three charts
    .venv/bin/python tools/profile_routes.py basics     # the routes whose path holds "basics"

SUDARSHANA_ENGINE=off times the Python alone (the default times whatever answers today)."""
import json
import os
import statistics
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from server import auth  # noqa: E402

auth.REQUIRED = False

from fastapi.testclient import TestClient  # noqa: E402

from core_logic import jhd_io  # noqa: E402
from server.app import app  # noqa: E402
from server.jsonenc import to_jsonable  # noqa: E402

SAMPLES = os.path.join(os.path.dirname(__file__), "..", "data", "sample_charts")
CHARTS = ["Mahatma Gandhi", "Ramana Maharshi", "Prof. B. V. Raman"]
NOW = {"year": 2026, "month": 12, "day": 2, "hour_local": 12.0, "tz_east_hours": 5.5, "longitude_east": 77.59, "latitude": 12.97,
       "altitude_m": 0.0, "gregorian": True, "place": "Bengaluru", "pressure_hpa": 1013.25, "temperature_c": 20.0}


def birth(name: str) -> dict:
    with open(os.path.join(SAMPLES, name + ".jhd"), encoding="utf-8", errors="ignore") as f:
        return to_jsonable(jhd_io.to_birth_data(jhd_io.parse_jhd_string(f.read())))


def requests(b: dict, c: TestClient) -> list[tuple[str, str, dict]]:
    """(page, path, body) of what the pages ask, the lists' first choices taken from the app's own listings."""
    event = c.get("/api/muhurta/events").json()[0]["id"]
    calendar = c.get("/api/festivals/calendars").json()[0]["id"]
    when = {"year": 2026, "month": 12, "day": 2, "hour_local": 12.0, "tz_east_hours": 5.5}
    ms = lambda y: int(time.mktime((y, 1, 1, 0, 0, 0, 0, 0, 0)) * 1000)  # noqa: E731
    return [
        ("Home", "/api/basics", {"birth": b, "name": ""}),
        ("Home", "/api/key_info", {"birth": b, "division": 1}),
        ("Home", "/api/vargas", {"birth": b}),
        ("Home", "/api/panel", {"birth": b, "spec": {"kind": "varga", "d": 9}, "view": "standard"}),
        ("Home", "/api/houses", {"birth": b, "ref": 0}),
        ("Home", "/api/kp", {"birth": b, "ref": 0}),
        ("Home", "/api/graha_insights", {"birth": b, "division": 1}),
        ("Home", "/api/aspect_table", {"birth": b, "division": 1, "ref": 0}),
        ("Balas", "/api/strengths", {"birth": b}),
        ("Balas", "/api/ashtakavarga", {"birth": b, "division": 1, "lagna": None}),
        ("Balas", "/api/yogas", {"birth": b, "group": 0, "division": 1}),
        ("Balas", "/api/bars", {"birth": b, "kind": "graha", "division": 1}),
        ("Dasas", "/api/dasa", {"birth": b, "key": "vimsottari_dasa", "path": []}),
        ("Dasas", "/api/dasa/best", {"birth": b}),
        ("Transits", "/api/transit", {"natal": b, "birth": NOW, "reference": 0}),
        ("Transits", "/api/transit/domains", {"natal": b, "birth": NOW}),
        ("Transits", "/api/modes/tajaka", {"birth": b, "year": 2026}),
        ("Transits", "/api/modes/special_search", {"birth": b, "when": when}),
        ("Calendar", "/api/timeline", {"birth": b, "year": 2026}),
        ("Muhurta", "/api/panchanga", {"birth": NOW, "offset": 0, "days": 7}),
        ("Muhurta", "/api/muhurta/day", {"birth": NOW, "lunar": "purnimanta"}),
        ("Muhurta", "/api/muhurta/find", {"birth": NOW, "event": event, "natal": b}),
        ("Muhurta", "/api/festivals", {"birth": NOW, "calendar": calendar}),
        ("Longevity", "/api/longevity", {"birth": b}),
        ("Chakras", "/api/chakras", {"natal": b, "birth": NOW, "options": {}}),
        ("Matching", "/api/matching/compare", {"bride": b, "groom": birth(CHARTS[2]), "bride_name": "", "groom_name": ""}),
        ("Astrocartography", "/api/astrocartography", {"birth": b, "bhava_of": None, "bhava_system": 0}),
        ("Finance", "/api/finance/events", {"birth": NOW, "start_ms": ms(2025), "end_ms": ms(2027)}),
        ("Traditions", "/api/traditions", {"birth": b, "part": "western"}),
        ("Report", "/api/report", {"birth": b, "name": "", "title": "", "complete": True, "place": ""}),
    ]


def main() -> None:
    only = sys.argv[1] if len(sys.argv) > 1 else ""
    c = TestClient(app, base_url="http://127.0.0.1")
    times: dict[tuple[str, str], list[float]] = {}
    for name in CHARTS:
        for page, path, body in requests(birth(name), c):
            if only not in path:
                continue
            t = time.perf_counter()
            r = c.post(path, content=json.dumps(body), headers={"content-type": "application/json"})
            took = time.perf_counter() - t
            if r.status_code != 200:
                print("%s %s: %d %s" % (name, path, r.status_code, r.text[:200]), file=sys.stderr)
                continue
            times.setdefault((page, path), []).append(took)
    rows = sorted(((statistics.median(v), max(v), page, path) for (page, path), v in times.items()), reverse=True)
    print("| Route | Page | Median (s) | Slowest (s) |\n|---|---|---|---|")
    for med, top, page, path in rows:
        print("| `%s` | %s | %.2f | %.2f |" % (path, page, med, top))
    print("\nTotal of the medians: %.1f s, %s" % (sum(r[0] for r in rows), "engine on" if os.environ.get("SUDARSHANA_ENGINE") != "off" else "Python only"))


if __name__ == "__main__":
    main()
