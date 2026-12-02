"""Market OHLC (Yahoo stocks + CCXT crypto) and astrology event overlays for the Finance tab."""
from __future__ import annotations

import math
import threading
import time
from datetime import datetime, timezone
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError
from typing import Any, Optional
from urllib.parse import quote

import httpx

from core_logic import ephemeris as E, time_search as JS
from core_logic.natal_chart import is_combust
from core_logic.panchanga import TITHI_NAMES

from .basics import PLANETS, SIGNS
from .settings import SIGNS as SIGN_NAMES

# the grahas that go retrograde (the nodes' wobble is no retrogression), and those shown combust, as on the Timeline tab
RETRO_BODIES = ("Mercury", "Venus", "Mars", "Jupiter", "Saturn", "Uranus", "Neptune", "Pluto")
POINTS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"]    # is_combust's numbering, from 1
COMBUST_BODIES = ("Mars", "Mercury", "Jupiter", "Venus", "Saturn")
OUTER = ("Uranus", "Neptune", "Pluto")
MINUTE = 1.0 / 1440.0
REACH = 400.0       # days a period going at the window's edge is followed out to find its real start or end
YAHOO_RANGES = {"1d", "5d", "1mo", "3mo", "6mo", "1y", "2y", "5y", "10y", "ytd", "max"}
YAHOO_INTERVALS = {"1m", "2m", "5m", "15m", "30m", "60m", "90m", "1h", "1d", "5d", "1wk", "1mo"}
# each interval's length, for where a bar ends
INTERVAL_MS = {"1m": 60_000, "2m": 120_000, "5m": 300_000, "15m": 900_000, "30m": 1_800_000, "60m": 3_600_000,
               "90m": 5_400_000, "1h": 3_600_000, "1d": 86_400_000, "5d": 5 * 86_400_000, "1wk": 7 * 86_400_000,
               "1mo": 30 * 86_400_000}
# how far back Yahoo keeps bars of each intraday interval (a day short of its limit, to stay clear of it): asked for
# earlier, it refuses the whole request
YAHOO_KEEPS_MS = {"1m": 29 * 86_400_000, "2m": 59 * 86_400_000, "5m": 59 * 86_400_000, "15m": 59 * 86_400_000,
                  "30m": 59 * 86_400_000, "90m": 59 * 86_400_000, "60m": 729 * 86_400_000, "1h": 729 * 86_400_000}
# fixed window length for each Yahoo/CCXT range label (pan slides this window; duration stays put)
RANGE_MS = {
    "1d": 86_400_000,
    "5d": 5 * 86_400_000,
    "1mo": 30 * 86_400_000,
    "3mo": 90 * 86_400_000,
    "6mo": 180 * 86_400_000,
    "1y": 365 * 86_400_000,
    "2y": 730 * 86_400_000,
    "5y": 1825 * 86_400_000,
    "10y": 3650 * 86_400_000,
    "ytd": 365 * 86_400_000,
    "max": 3650 * 86_400_000,
}
# shortcut: Yahoo chart endpoint is unofficial and may rate-limit or change; swap to a keyed provider when that breaks
YAHOO_CHART = "https://query1.finance.yahoo.com/v8/finance/chart/{symbol}"
UA = "Mozilla/5.0 (compatible; Sudarshana/0.1; +https://github.com/)"


def _iso(jd: float, tz_east: float) -> str:
    # to the second first: a moment in a day's last half second is the next day's 00:00:00, not this one's (nor hour 24)
    t = datetime.fromtimestamp(round(_ms(jd) / 1000.0 + tz_east * 3600.0), tz=timezone.utc)
    return t.strftime("%Y-%m-%dT%H:%M:%S")


def _ms(jd: float) -> int:
    """Unix ms from JD UT, to the second (a moment in a day's last half second is the next day's)."""
    return int(round((jd - 2440587.5) * 86400.0)) * 1000


def _parse_symbol(symbol: str) -> tuple[str, Optional[str], str]:
    """Return (source, exchange_or_None, market_symbol). ``binance:BTC/USDT`` or ``BTC/USDT`` → ccxt; else yahoo."""
    s = symbol.strip()
    if not s:
        raise ValueError("Enter a symbol (e.g. AAPL or BTC/USDT).")
    if ":" in s and "/" in s.split(":", 1)[1]:
        ex, pair = s.split(":", 1)
        return "ccxt", ex.lower(), pair.upper()
    if "/" in s:
        return "ccxt", None, s.upper()
    return "yahoo", None, s.upper()


def _window_bounds(range_: str, end_ms: Optional[int], buffer: int = 1) -> tuple[int, int]:
    """Start/end (ms) for a range window ending at end_ms (or now). ``buffer`` multiplies the span so the UI can pan locally."""
    now = int(time.time() * 1000)
    end = min(int(end_ms), now) if end_ms is not None else now
    span = RANGE_MS.get(range_, 365 * 86_400_000) * max(1, min(int(buffer or 1), 10))
    return end - span, end


def _bar_ends(bars: list[dict], interval: str, zone: str, regular: Optional[dict]) -> None:
    """Each bar's end, ``e`` (unix ms): its interval on, cut at its session's close (the regular session's closing time
    by the exchange's clock, from Yahoo's current trading period), so a daily bar ends at the day's close; a market open
    round the clock (no session, or one of 23 hours or more) ends each bar its interval on"""
    step = INTERVAL_MS.get(interval, 86_400_000)
    close = None
    try:
        tz = ZoneInfo(zone)
        if regular and regular.get("end") and regular.get("start") and regular["end"] - regular["start"] < 23 * 3600:
            close = datetime.fromtimestamp(regular["end"], tz).time()
    except (ZoneInfoNotFoundError, ValueError, TypeError, OverflowError):
        close = None
    for b in bars:
        e = b["t"] + step
        if close is not None:
            at = datetime.fromtimestamp(b["t"] / 1000.0, tz)
            shut = int(datetime.combine(at.date(), close, tz).timestamp() * 1000)
            if shut > b["t"]:
                e = min(e, shut)
        b["e"] = e


def yahoo_ohlc(symbol: str, range_: str = "1y", interval: str = "1d", end_ms: Optional[int] = None,
               buffer: int = 1) -> dict[str, Any]:
    if range_ not in YAHOO_RANGES:
        raise ValueError("range must be one of: %s" % ", ".join(sorted(YAHOO_RANGES)))
    if interval not in YAHOO_INTERVALS:
        raise ValueError("interval must be one of: %s" % ", ".join(sorted(YAHOO_INTERVALS)))
    start_ms, end = _window_bounds(range_, end_ms, buffer)
    keeps = YAHOO_KEEPS_MS.get(interval)
    if keeps:     # only as far back as Yahoo keeps these bars; a window wholly before that: the earliest it keeps
        earliest = int(time.time() * 1000) - keeps
        if start_ms < earliest:
            start_ms, end = earliest, max(end, min(earliest + (end - start_ms), int(time.time() * 1000)))
    url = YAHOO_CHART.format(symbol=quote(symbol, safe="^=."))
    p1 = max(0, start_ms // 1000)
    p2 = max(p1 + 1, end // 1000 + 1)  # Yahoo's period2 is exclusive
    params = {"period1": p1, "period2": p2, "interval": interval, "events": "div,splits"}
    with httpx.Client(timeout=30.0, headers={"User-Agent": UA}) as client:
        r = client.get(url, params=params)
    if r.status_code == 404:
        raise ValueError("Yahoo has no data for %s." % symbol)
    if r.status_code == 429:
        raise ValueError("Yahoo rate-limited the request; try again shortly.")
    if r.status_code >= 400:
        raise ValueError("Yahoo refused the request (%s)." % r.status_code)
    payload = r.json()
    result = (payload.get("chart") or {}).get("result")
    if not result:
        err = ((payload.get("chart") or {}).get("error") or {}).get("description") or "no chart data"
        raise ValueError("Yahoo: %s" % err)
    meta, ts = result[0].get("meta") or {}, result[0].get("timestamp") or []
    q = ((result[0].get("indicators") or {}).get("quote") or [{}])[0]
    o, h, l, c, v = q.get("open") or [], q.get("high") or [], q.get("low") or [], q.get("close") or [], q.get("volume") or []
    bars = []
    for i, t in enumerate(ts):
        # the window's bars only: to an intraday window ending in the past Yahoo adds its latest price as one more bar (at
        # the last close, months later, volume 0), which shrank the chart's count of the timeframe's width to 2 bars and
        # put that day's candle next to the window's last
        if i >= len(c) or c[i] is None or int(t) * 1000 > end:
            continue
        bars.append({
            "t": int(t) * 1000,
            "o": o[i] if i < len(o) else None,
            "h": h[i] if i < len(h) else None,
            "l": l[i] if i < len(l) else None,
            "c": c[i],
            "v": v[i] if i < len(v) else None,
        })
    zone = meta.get("exchangeTimezoneName") or "UTC"
    _bar_ends(bars, interval, zone, (meta.get("currentTradingPeriod") or {}).get("regular"))
    return {
        "source": "yahoo",
        "symbol": meta.get("symbol") or symbol,
        "name": meta.get("longName") or meta.get("shortName") or symbol,
        "currency": meta.get("currency"),
        "exchange": meta.get("exchangeName") or meta.get("fullExchangeName"),
        "timezone": zone,     # where it is listed (America/New_York)
        "range": range_,
        "interval": interval,
        "end_ms": end,
        "bars": bars,
    }


def ccxt_ohlc(symbol: str, exchange: Optional[str] = None, range_: str = "1y", interval: str = "1d",
              end_ms: Optional[int] = None, buffer: int = 1) -> dict[str, Any]:
    try:
        import ccxt  # type: ignore
    except ImportError as e:
        raise ValueError("Install ccxt for crypto data: pip install ccxt") from e
    # map our interval labels to ccxt timeframes
    tf = {"1m": "1m", "5m": "5m", "15m": "15m", "30m": "30m", "60m": "1h", "1h": "1h", "1d": "1d", "1wk": "1w", "1mo": "1M"}.get(interval)
    if not tf:
        raise ValueError("CCXT interval must be one of 1m, 5m, 15m, 30m, 1h, 1d, 1wk, 1mo")
    start_ms, end = _window_bounds(range_, end_ms, buffer)
    name = (exchange or "binance").lower()
    if name not in ccxt.exchanges:   # an exchange's id only: getattr would reach anything else the module holds
        raise ValueError("Unknown CCXT exchange %r." % exchange)
    ex = getattr(ccxt, name)({"enableRateLimit": True})
    if not ex.has.get("fetchOHLCV"):
        raise ValueError("%s does not support OHLCV." % name)
    try:
        raw = ex.fetch_ohlcv(symbol, timeframe=tf, since=start_ms, limit=1000)
    except Exception as e:  # ccxt raises many typed errors
        raise ValueError("CCXT %s: %s" % (name, e)) from e
    bars = [{"t": int(row[0]), "o": row[1], "h": row[2], "l": row[3], "c": row[4], "v": row[5]}
            for row in raw if int(row[0]) <= end]
    _bar_ends(bars, interval, "UTC", None)     # crypto trades round the clock: a bar ends its interval on
    return {
        "source": "ccxt",
        "symbol": symbol,
        "name": symbol,
        "currency": symbol.split("/")[-1] if "/" in symbol else None,
        "exchange": name,
        "timezone": "UTC",     # crypto trades round the clock; its exchanges keep UTC
        "range": range_,
        "interval": interval,
        "end_ms": end,
        "bars": bars,
    }


# The bars as fetched, kept a while: the latest bars a minute (they change as the market trades), earlier ones (a pan
# back, ``end_ms`` set) an hour; so a timeframe gone back to, a refresh, or a second viewer doesn't ask Yahoo again
_OHLC_KEPT: dict[tuple, tuple[float, dict]] = {}
_OHLC_LOCK = threading.Lock()
LIVE_KEEP_S, PAST_KEEP_S = 60.0, 3600.0


def ohlc(symbol: str, range_: str = "1y", interval: str = "1d", exchange: Optional[str] = None,
         end_ms: Optional[int] = None, buffer: int = 1) -> dict[str, Any]:
    key = (symbol.strip().upper(), range_, interval, (exchange or "").lower(), end_ms, buffer)
    now = time.monotonic()
    with _OHLC_LOCK:
        hit = _OHLC_KEPT.get(key)
        if hit and now - hit[0] < (LIVE_KEEP_S if end_ms is None else PAST_KEEP_S):
            return hit[1]
    out = _ohlc(symbol, range_, interval, exchange, end_ms, buffer)
    with _OHLC_LOCK:
        _OHLC_KEPT[key] = (now, out)
        for k in [k for k, (at, _) in _OHLC_KEPT.items() if now - at > PAST_KEEP_S]:
            del _OHLC_KEPT[k]
    return out


def _ohlc(symbol: str, range_: str, interval: str, exchange: Optional[str], end_ms: Optional[int],
          buffer: int) -> dict[str, Any]:
    source, ex, market = _parse_symbol(symbol)
    if exchange:
        source, ex = "ccxt", exchange.lower()
    if source == "ccxt":
        return ccxt_ohlc(market, ex, range_, interval, end_ms, buffer)
    return yahoo_ohlc(market, range_, interval, end_ms, buffer)


# common crypto pairs for typeahead when the query looks like a coin ticker
CRYPTO_HINTS = (
    ("BTC", "BTC/USDT", "Bitcoin"),
    ("ETH", "ETH/USDT", "Ethereum"),
    ("SOL", "SOL/USDT", "Solana"),
    ("XRP", "XRP/USDT", "XRP"),
    ("BNB", "BNB/USDT", "BNB"),
    ("DOGE", "DOGE/USDT", "Dogecoin"),
    ("ADA", "ADA/USDT", "Cardano"),
    ("AVAX", "AVAX/USDT", "Avalanche"),
    ("DOT", "DOT/USDT", "Polkadot"),
    ("LINK", "LINK/USDT", "Chainlink"),
    ("MATIC", "MATIC/USDT", "Polygon"),
    ("LTC", "LTC/USDT", "Litecoin"),
)
YAHOO_SEARCH = "https://query1.finance.yahoo.com/v1/finance/search"


def search_symbols(q: str, limit: int = 8) -> list[dict[str, Any]]:
    """Typeahead: Yahoo equity/ETF/index hits plus matching crypto pairs."""
    q = (q or "").strip()
    if len(q) < 1:
        return []
    limit = max(1, min(limit, 12))
    out: list[dict[str, Any]] = []
    seen: set[str] = set()
    uq = q.upper()

    for coin, pair, name in CRYPTO_HINTS:
        if uq in coin or uq in pair or uq in name.upper():
            if pair not in seen:
                seen.add(pair)
                out.append({"symbol": pair, "name": name, "exchange": "binance", "type": "crypto", "source": "ccxt"})
            if len(out) >= limit:
                return out

    try:
        with httpx.Client(timeout=8.0, headers={"User-Agent": UA}) as client:
            r = client.get(YAHOO_SEARCH, params={"q": q, "quotesCount": limit, "newsCount": 0, "listsCount": 0})
        if r.status_code == 200:
            for row in (r.json().get("quotes") or []):
                sym = (row.get("symbol") or "").strip()
                if not sym or sym in seen:
                    continue
                seen.add(sym)
                out.append({
                    "symbol": sym,
                    "name": row.get("shortname") or row.get("longname") or sym,
                    "exchange": row.get("exchDisp") or row.get("exchange") or "",
                    "type": row.get("quoteType") or row.get("typeDisp") or "equity",
                    "source": "yahoo",
                })
                if len(out) >= limit:
                    break
    except httpx.HTTPError:
        pass  # crypto hints alone still help
    return out[:limit]


def _ingress(birth, body: str, j: float, to: int) -> dict:
    sign = SIGNS[to]
    return {
        "kind": "ingress",
        "jd": j,
        "t": _ms(j),
        "iso": _iso(j, birth.tz_east_hours),
        "bodies": [body],
        "sign": sign,
        "label": "Entry into %s" % sign,
        "detail": "%s enters %s" % (body, SIGN_NAMES[to]),
    }


def _ingresses(birth, cfg, jd0: float, jd1: float) -> list[dict]:
    """Every sign entry of the grahas but the Moon, forward and retrograde (time_search's steps)."""
    return [_ingress(birth, p, j, to) for i, p in enumerate(PLANETS) if p != "Moon"
            for j, to in JS.part_entries(JS.body_longitude(i + 1, cfg, birth), jd0, jd1, 30.0, JS._step(i + 1, None, False, False),
                                         JS.MAX_SPEED[p])]


def _where(lon: float) -> dict:
    return {"sign": SIGNS[int(lon // 30.0) % 12], "deg": lon % 30.0}


def _conjunctions(birth, cfg, jd0: float, jd1: float) -> list[dict]:
    """Exact conjunctions and oppositions between the nine (skip Rahu–Ketu and unreachable pairs)."""
    skip = {(1, 4), (1, 6), (4, 6), (8, 9)}

    def hits(a, b, target):
        j = jd0
        while True:
            j = JS.longitude_event(j, a, target, b, cfg=cfg, birth=birth, stop=jd1)
            if j > jd1:
                return
            yield j

    out = []
    for a in range(1, 10):
        lon_a = JS.body_longitude(a, cfg, birth)
        for b in range(a + 1, 10):
            if (a, b) == (8, 9):
                continue
            for j in hits(a, b, 0.0):
                out.append({
                    "kind": "conjunction",
                    "jd": j,
                    "t": _ms(j),
                    "iso": _iso(j, birth.tz_east_hours),
                    "bodies": [PLANETS[a - 1], PLANETS[b - 1]],
                    **_where(lon_a(j)),
                    "label": "Conjunction",
                    "detail": "%s conjunct %s" % (PLANETS[a - 1], PLANETS[b - 1]),
                })
            if (a, b) not in skip:
                for j in hits(a, b, 180.0):
                    out.append({
                        "kind": "opposition",
                        "jd": j,
                        "t": _ms(j),
                        "iso": _iso(j, birth.tz_east_hours),
                        "bodies": [PLANETS[a - 1], PLANETS[b - 1]],
                        **_where(lon_a(j)),
                        "label": "Opposition",
                        "detail": "%s opposite %s" % (PLANETS[a - 1], PLANETS[b - 1]),
                    })
    return out


def _runs(state, jd0: float, jd1: float, step: float = 1.0) -> list[tuple[Optional[float], Optional[float]]]:
    """The runs [start, end] (JD UT) where ``state`` holds over [jd0, jd1]: sampled every ``step`` days, each change cut to
    the minute. A run going at either end is followed outward to its real start or end; None past ``REACH`` days."""
    def edge(lo: float, hi: float) -> float:     # state(lo) != state(hi): the moment it flips
        s0 = state(lo)
        while hi - lo > MINUTE / 2:
            m = lo + (hi - lo) * 0.5
            lo, hi = (m, hi) if state(m) == s0 else (lo, m)
        return hi

    def outward(j: float, d: float) -> Optional[float]:
        for _ in range(int(REACH / abs(d))):
            if not state(j + d):
                return edge(*sorted((j, j + d)))
            j += d
        return None

    n = max(1, int(math.ceil((jd1 - jd0) / step)))
    xs = [jd0 + (jd1 - jd0) * i / n for i in range(n + 1)]
    inside = bool(state(xs[0]))
    start = outward(xs[0], -step) if inside else None
    out = []
    for a, b in zip(xs, xs[1:]):
        now = bool(state(b))
        if now != inside:
            t = edge(a, b)
            if now:
                start = t
            else:
                out.append((start, t))
            inside = now
    if inside:
        out.append((start, outward(xs[-1], step)))
    return out


def _periods(birth, cfg, jd0: float, jd1: float, want: set, classical: bool) -> list[dict]:
    """Retrogression and combustion as periods, each with its real start and end (``t`` / ``t_end``; ``open_start`` /
    ``open_end`` when beyond ``REACH`` days). Combustion follows the combustion setting, as everywhere else in the app."""
    cache: dict[float, dict] = {}

    def at(jd: float) -> dict:
        if jd not in cache:
            cache[jd] = E.planet_positions(jd, cfg, birth, include_outer=True)
        return cache[jd]

    def combust(jd: float, b: str) -> bool:
        p = at(jd)
        return is_combust(POINTS.index(b) + 1, [0.0] + [p[x]["lon"] for x in POINTS],
                          [False] + [p[x]["speed"] < 0 for x in POINTS], classical=classical)

    def row(kind: str, b: str, s: Optional[float], e: Optional[float], label: str, detail: str) -> dict:
        tz = birth.tz_east_hours
        sign_from = None if s is None else SIGNS[int(at(s)[b]["lon"] // 30.0) % 12]
        sign_to = None if e is None else SIGNS[int(at(e)[b]["lon"] // 30.0) % 12]
        return {     # a start or end beyond REACH: the window's end, flagged open
            "kind": kind,
            "jd": s if s is not None else jd0,
            "t": _ms(s if s is not None else jd0),
            "t_end": _ms(e if e is not None else jd1),
            "open_start": s is None,
            "open_end": e is None,
            "iso": None if s is None else _iso(s, tz),
            "iso_end": None if e is None else _iso(e, tz),
            "bodies": [b] if kind == "station" else [b, "Sun"],
            "sign": sign_from,
            "sign_to": sign_to,
            "label": label,
            "detail": detail,
            "retrograde": kind == "station",
        }

    out = []
    if "station" in want:
        for b in RETRO_BODIES:
            for s, e in _runs(lambda j, b=b: at(j)[b]["speed"] < 0.0, jd0, jd1):
                out.append(row("station", b, s, e, "Retrograde", "%s retrograde" % b))
    if "combustion" in want:
        for b in COMBUST_BODIES:
            for s, e in _runs(lambda j, b=b: combust(j, b), jd0, jd1):
                out.append(row("combustion", b, s, e, "Combust", "%s combust" % b))
    return out


def tithi_name(n: int) -> str:
    """Tithi n (1 .. 30) by name: Purnima and Amavasya alone, the rest with their paksha."""
    if n in (15, 30):
        return TITHI_NAMES[n - 1]
    return "%s %s" % ("Shukla" if n < 15 else "Krishna", TITHI_NAMES[n - 1])


def _phases(birth, cfg, jd0: float, jd1: float, tithis: list[int]) -> list[dict]:
    """The chosen tithis, each at the moment it ends (the Moon (n x 12)deg ahead of the Sun): Purnima's end is the
    exact Full Moon, Amavasya's the exact New Moon. The first is marked above the candle, the second below."""
    tz = birth.tz_east_hours
    out = []
    for place, n in zip(("above", "below"), tithis):
        name = tithi_name(n)
        phase = " (Full Moon)" if n == 15 else " (New Moon)" if n == 30 else ""
        j = jd0
        while True:
            j = JS.longitude_event(j, 2, (n * 12.0) % 360.0, 1, cfg=cfg, birth=birth, stop=jd1)
            if j > jd1:
                break
            s = JS.longitude_event(j, 2, (n - 1) * 12.0, 1, backward=True, cfg=cfg, birth=birth)
            out.append({
                "kind": "phase",
                "jd": j,
                "t": _ms(j),
                "iso": _iso(j, tz),
                "t_start": _ms(s),
                "iso_start": _iso(s, tz),
                "bodies": ["Moon"],
                "sign": None,
                "tithi": n,
                "place": place,
                "label": name + phase,
                "detail": "%s ends%s" % (name, phase),
            })
    return out


def _outer_lon(name: str, cfg):
    return lambda jd: E.planet_positions(jd, cfg, include_outer=True)[name]["lon"]


def _outer_ingresses(birth, cfg, jd0: float, jd1: float) -> list[dict]:
    """Sign entries of Uranus, Neptune and Pluto, forward and retrograde (10-day steps, as time_search's)."""
    return [_ingress(birth, name, j, to) for name in OUTER for j, to in JS.part_entries(_outer_lon(name, cfg), jd0, jd1, 30.0, 10.0, JS.MAX_SPEED[name])]


def _outer_aspects(birth, cfg, jd0: float, jd1: float) -> list[dict]:
    """Conjunctions / oppositions of Uranus/Neptune/Pluto with Sun..Saturn."""
    out = []
    for name in OUTER:
        fa = _outer_lon(name, cfg)
        for b, other in enumerate(PLANETS[:7], start=1):
            fb = JS.body_longitude(b, cfg, birth)
            # time_search's steps: the Moon laps an outer planet in ~27 days, Mercury loops back over one in weeks, so
            # a longer step steps over crossings (40 days missed a third of the Moon's)
            step = 3.0 if b == 2 else 10.0
            for target, kind, word in ((0.0, "conjunction", "conjunct"), (180.0, "opposition", "opposite")):
                j = jd0
                while True:
                    f = lambda t, _fa=fa, _fb=fb, _tg=target: (_fa(t) - _fb(t) - _tg) % 360.0  # noqa: E731
                    j = JS._crossing(f, j, step, JS.SECOND, jd1, JS.MAX_SPEED[name] + JS.MAX_SPEED[other])
                    if j > jd1:
                        break
                    out.append({
                        "kind": kind,
                        "jd": j,
                        "t": _ms(j),
                        "iso": _iso(j, birth.tz_east_hours),
                        "bodies": [name, other],
                        **_where(fa(j)),
                        "label": kind.capitalize(),
                        "detail": "%s %s %s" % (name, word, other),
                    })
    return out


def _eclipses(birth, jd0: float, jd1: float) -> list[dict]:
    out = []
    for kind in ("solar", "lunar"):
        j = jd0
        for _ in range(40):  # hard cap; ~2 eclipses/year/kind
            try:
                e = E.next_eclipse(j, kind, birth=None, backward=False)
            except Exception:
                break
            jmax = e["max_jd"]
            if jmax > jd1:
                break
            if jmax >= jd0:
                sign = SIGNS[int(e["sun_lon"] // 30)] if kind == "solar" else SIGNS[int(e["moon_lon"] // 30)]
                out.append({
                    "kind": "eclipse",
                    "jd": jmax,
                    "t": _ms(jmax),
                    "iso": _iso(jmax, birth.tz_east_hours),
                    "bodies": ["Sun", "Moon"] if kind == "solar" else ["Moon"],
                    "sign": sign,
                    "label": "%s eclipse" % kind.capitalize(),
                    "detail": "%s %s eclipse in %s" % (e["type"].capitalize(), kind, SIGN_NAMES[SIGNS.index(sign)]),
                    "eclipse": kind,
                    "type": e["type"],
                })
            j = jmax + 1.0 / 24.0
    return out


def events(birth, cfg, start_ms: int, end_ms: int, kinds: Optional[list[str]] = None,
           tithis: Optional[list[int]] = None, classical: bool = True) -> list[dict]:
    """Astrology events in [start_ms, end_ms] (unix ms UTC), for chart overlays: moments (``t``), and periods
    (retrogression and combustion, ``t`` to ``t_end``). ``tithis``: the tithi marked above the candle and the one below."""
    check_span(start_ms, end_ms)
    return _events(birth, cfg, start_ms, end_ms, kinds, tithis, classical)


def _events(birth, cfg, start_ms: int, end_ms: int, kinds: Optional[list[str]], tithis: Optional[list[int]],
            classical: bool) -> list[dict]:
    start = datetime.fromtimestamp(start_ms / 1000.0, tz=timezone.utc)
    end = datetime.fromtimestamp(end_ms / 1000.0, tz=timezone.utc)
    jd0 = E.julian_day_ut(start.year, start.month, start.day, start.hour + start.minute / 60.0 + start.second / 3600.0, True)
    jd1 = E.julian_day_ut(end.year, end.month, end.day, end.hour + end.minute / 60.0 + end.second / 3600.0, True)
    want = set(kinds or ["ingress", "conjunction", "opposition", "station", "eclipse", "combustion", "phase"])
    out: list[dict] = []
    if "ingress" in want:
        out += _ingresses(birth, cfg, jd0, jd1)
        out += _outer_ingresses(birth, cfg, jd0, jd1)
    if want & {"conjunction", "opposition"}:
        for ev in _conjunctions(birth, cfg, jd0, jd1):
            if ev["kind"] in want:
                out.append(ev)
        for ev in _outer_aspects(birth, cfg, jd0, jd1):
            if ev["kind"] in want:
                out.append(ev)
    if want & {"station", "combustion"}:
        out += _periods(birth, cfg, jd0, jd1, want, classical)
    if "phase" in want:
        out += _phases(birth, cfg, jd0, jd1, list(tithis or [15, 30]))
    if "eclipse" in want:
        out += _eclipses(birth, jd0, jd1)
    out.sort(key=lambda e: e["jd"])
    return out


def check_span(start_ms: int, end_ms: int) -> None:
    if end_ms <= start_ms:
        raise ValueError("end must be after start")
    # ~3 years max — event search is O(planets × crossings)
    if end_ms - start_ms > 3 * 365.25 * 86400_000:
        raise ValueError("Overlay span is capped at 3 years.")


# The overlays are found a block of days at a time and each block is kept once found (service.finance_events), so a
# pan, a zoom or a new bar asks only for the blocks it hasn't seen; conjunctions and oppositions are one search, one group
BLOCK_MS = 60 * 86_400_000
GROUPS = (("ingress",), ("conjunction", "opposition"), ("station",), ("combustion",), ("phase",), ("eclipse",))


def blocks_events(birth, cfg, first: int, last: int, group: tuple, tithis: Optional[list[int]],
                  classical: bool) -> dict[int, list[dict]]:
    """Blocks ``first`` .. ``last`` of one group, found in one search and split: each moment in the block it falls in
    ([block start, next block's start)), each period (its real start and end) in every block it covers."""
    a, z = first * BLOCK_MS, (last + 1) * BLOCK_MS
    out: dict[int, list[dict]] = {b: [] for b in range(first, last + 1)}
    for e in _events(birth, cfg, a, z, list(group), tithis, classical):
        if "t_end" in e:
            for b in range(max(first, e["t"] // BLOCK_MS), min(last, e["t_end"] // BLOCK_MS) + 1):
                out[b].append(e)
        elif a <= e["t"] < z:
            out[e["t"] // BLOCK_MS].append(e)
    return out


def events_from_blocks(fetch, start_ms: int, end_ms: int, kinds: Optional[list[str]] = None) -> list[dict]:
    """``events`` over [start_ms, end_ms], put together from ``fetch(group, first, last)`` (the rows of those blocks,
    kept): the moments in the span, the periods over it, one found from two blocks (its edges a few seconds apart, the
    blocks' samples differing) taken once. Rows from ``fetch`` are never changed."""
    check_span(start_ms, end_ms)
    want = set(kinds or ["ingress", "conjunction", "opposition", "station", "eclipse", "combustion", "phase"])
    out: list[dict] = []
    for group in GROUPS:
        if not want & set(group):
            continue
        periods: list[dict] = []
        for e in fetch(group, start_ms // BLOCK_MS, end_ms // BLOCK_MS):
            if e["kind"] not in want:
                continue
            if "t_end" not in e:
                if start_ms <= e["t"] <= end_ms:
                    out.append(e)
            elif e["t"] <= end_ms and e["t_end"] >= start_ms:
                periods.append(e)
        periods.sort(key=lambda e: (e["kind"], e["bodies"], e["t"]))
        kept: list[dict] = []
        for e in periods:     # a graha's periods of a kind never overlap: two that do are one
            had = kept[-1] if kept else None
            if had and had["kind"] == e["kind"] and had["bodies"] == e["bodies"] and e["t"] <= had["t_end"]:
                if e["t_end"] > had["t_end"]:
                    kept[-1] = {**had, "t_end": e["t_end"], "iso_end": e["iso_end"], "open_end": e["open_end"],
                                "sign_to": e["sign_to"]}
                continue
            kept.append(e)
        for e in kept:     # an open end stops at the span's edge, as a search over the span alone has it
            if e["open_start"] and e["t"] < start_ms:
                e = {**e, "t": start_ms}
            if e["open_end"] and e["t_end"] > end_ms:
                e = {**e, "t_end": end_ms}
            out.append(e)
    out.sort(key=lambda e: e["t"])
    return out
