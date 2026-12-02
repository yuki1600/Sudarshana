"""Finance tab: Yahoo/CCXT OHLC routing and astrology event overlays."""
import threading
import time
import unittest
from datetime import datetime, timezone
from unittest import mock

from fastapi.testclient import TestClient

from server import service
from server.app import app

client = TestClient(app)
BIRTH = {
    "year": 1863, "month": 1, "day": 12, "hour_local": 6.0, "tz_east_hours": 5.5,
    "longitude_east": 80.27, "latitude": 13.08, "altitude_m": 0, "gregorian": True, "place": "Chennai",
}


def post(url, birth=BIRTH, **body):
    r = client.post(url, json={"birth": birth, **body})
    assert r.status_code == 200, r.text
    return r.json()


class FinanceApi(unittest.TestCase):
    def test_ohlc_rejects_empty(self):
        self.assertEqual(client.post("/api/finance/ohlc", json={"symbol": ""}).status_code, 422)

    def test_ohlc_yahoo_aapl(self):
        r = client.post("/api/finance/ohlc", json={"symbol": "AAPL", "range": "1mo", "interval": "1d"})
        self.assertEqual(r.status_code, 200, r.text)
        body = r.json()
        self.assertEqual(body["source"], "yahoo")
        self.assertGreaterEqual(len(body["bars"]), 5)
        self.assertIn("c", body["bars"][0])
        self.assertIn("t", body["bars"][0])

    def test_yahoo_keeps_only_the_windows_bars(self):
        # to an hourly window ending in the past, Yahoo adds its latest price as one more bar (at the last close, volume
        # 0): it is no bar of the window
        hour = 3_600_000
        now = int(time.time() * 1000) // hour * hour
        end = now - 200 * 24 * hour
        ts = [end - 3 * hour, end - 2 * hour, end - hour, now - hour]
        payload = {"chart": {"result": [{
            "meta": {"symbol": "AAPL", "exchangeTimezoneName": "America/New_York"},
            "timestamp": [t // 1000 for t in ts],
            "indicators": {"quote": [{"open": [1.0] * 4, "high": [2.0] * 4, "low": [0.5] * 4, "close": [1.5] * 4,
                                      "volume": [10, 10, 10, 0]}]},
        }]}}
        got = mock.MagicMock(status_code=200)
        got.json.return_value = payload
        with mock.patch.object(service.FN.httpx, "Client") as made:
            made.return_value.__enter__.return_value.get.return_value = got
            out = service.FN.yahoo_ohlc("AAPL", "1mo", "60m", end_ms=end, buffer=3)
        self.assertEqual([b["t"] for b in out["bars"]], ts[:3])

    def test_ohlc_ccxt_pair(self):
        r = client.post("/api/finance/ohlc", json={"symbol": "BTC/USDT", "range": "1mo", "interval": "1d"})
        self.assertEqual(r.status_code, 200, r.text)
        body = r.json()
        self.assertEqual(body["source"], "ccxt")
        self.assertGreaterEqual(len(body["bars"]), 5)

    def test_events_ingress(self):
        end = datetime(2000, 3, 1, tzinfo=timezone.utc)
        start = datetime(2000, 1, 1, tzinfo=timezone.utc)
        rows = post("/api/finance/events",
                    start_ms=int(start.timestamp() * 1000),
                    end_ms=int(end.timestamp() * 1000),
                    kinds=["ingress", "eclipse"])
        self.assertTrue(any(e["kind"] == "ingress" for e in rows), rows[:3])
        self.assertTrue(all("t" in e and "label" in e for e in rows))


def ms(*a):
    return int(datetime(*a, tzinfo=timezone.utc).timestamp() * 1000)


class FinanceEvents(unittest.TestCase):
    def events(self, start, end, kinds, **body):
        return post("/api/finance/events", start_ms=ms(*start), end_ms=ms(*end), kinds=kinds, **body)

    def test_new_and_full_moon(self):
        rows = self.events((2000, 1, 1), (2000, 1, 31), ["phase"])
        new = [e for e in rows if e["tithi"] == 30]
        full = [e for e in rows if e["tithi"] == 15]
        # the New Moon of 6 January 2000 at 18:14 UT and the Full Moon of 21 January at 04:40 UT
        self.assertEqual(len(new), 1, rows)
        self.assertLess(abs(new[0]["t"] - ms(2000, 1, 6, 18, 14)), 120_000)
        self.assertEqual((new[0]["place"], new[0]["label"]), ("below", "Amavasya (New Moon)"))
        self.assertEqual(len(full), 1, rows)
        self.assertLess(abs(full[0]["t"] - ms(2000, 1, 21, 4, 40)), 120_000)
        self.assertEqual(full[0]["place"], "above")
        # Purnima began about a day before it ended
        self.assertTrue(0.6 * 86_400_000 < full[0]["t"] - full[0]["t_start"] < 1.2 * 86_400_000)

    def test_chosen_tithis(self):
        rows = self.events((2000, 1, 1), (2000, 1, 31), ["phase"], tithis=[5, 20])
        self.assertEqual({(e["tithi"], e["place"]) for e in rows}, {(5, "above"), (20, "below")})
        self.assertEqual(next(e for e in rows if e["tithi"] == 5)["label"], "Shukla Panchami")
        five = next(e for e in rows if e["tithi"] == 5)    # Shukla Panchami ends 60 degrees past the New Moon: 4 to 5 days on
        self.assertTrue(4 * 86_400_000 < five["t"] - ms(2000, 1, 6, 18, 14) < 6 * 86_400_000)
        self.assertEqual(client.post("/api/finance/events", json={"birth": BIRTH, "start_ms": 0, "end_ms": 1, "tithis": [0, 31]}).status_code, 422)

    def test_retrogression_is_a_period(self):
        rows = [e for e in self.events((2000, 2, 1), (2000, 4, 1), ["station"]) if e["bodies"] == ["Mercury"]]
        # Mercury went retrograde on 21 February 2000 and direct on 14 March (UT)
        self.assertEqual(len(rows), 1, rows)
        self.assertLess(abs(rows[0]["t"] - ms(2000, 2, 21, 12)), 86_400_000)
        self.assertLess(abs(rows[0]["t_end"] - ms(2000, 3, 14, 20)), 86_400_000)
        self.assertFalse(rows[0]["open_start"] or rows[0]["open_end"])

    def test_a_period_running_at_the_start_keeps_its_real_start(self):
        rows = [e for e in self.events((2000, 1, 1), (2000, 3, 1), ["station"]) if e["bodies"] == ["Saturn"]]
        # Saturn turned retrograde on 30 August 1999 and direct on 12 January 2000
        self.assertEqual(len(rows), 1, rows)
        self.assertLess(abs(rows[0]["t"] - ms(1999, 8, 30)), 2 * 86_400_000)
        self.assertLess(abs(rows[0]["t_end"] - ms(2000, 1, 12)), 2 * 86_400_000)

    def test_combustion_follows_the_setting(self):
        def mercury(classical):
            rows = self.events((2000, 1, 1), (2000, 3, 1), ["combustion"], settings={"combustion_classical": classical})
            return [e for e in rows if e["bodies"][0] == "Mercury"]
        fixed, classical = mercury(False), mercury(True)
        self.assertTrue(fixed and classical)
        long = lambda rows: max(e["t_end"] - e["t"] for e in rows)  # noqa: E731
        self.assertGreater(long(classical), long(fixed))     # 14 degrees against 6

    def test_requests_at_once_search_once(self):
        # two requests for the same blocks at once (events clicked through quickly): the second waits for the first's
        # search and takes its rows, instead of searching them again beside it
        groups, real = [], service.FN.blocks_events

        def slow(*a, **k):
            groups.append(a[4])
            time.sleep(0.3)
            return real(*a, **k)
        birth, out = service.BirthIn(**BIRTH), []
        ask = lambda: out.append(service.finance_events(birth, None, ms(1951, 1, 1), ms(1951, 3, 1), ["station"]))  # noqa: E731
        with mock.patch.object(service.FN, "blocks_events", slow):
            both = [threading.Thread(target=ask) for _ in range(2)]
            for t in both:
                t.start()
            for t in both:
                t.join()
        self.assertEqual(groups, [("station",)])
        self.assertEqual(len(out), 2)
        self.assertEqual(out[0], out[1])


if __name__ == "__main__":
    unittest.main()
