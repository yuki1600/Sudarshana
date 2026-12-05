# Design patterns

How a kind of thing is drawn, so the same thing looks the same in every tab. The user has settled each of these; read this
before UI work, reuse the pattern that fits, and when the user settles a new look (or changes one), add or edit its line here
in the same change. CLAUDE.md "UI rules" has the app-wide rules (colours, scrollbars, tab rows, persistence); this file is
the parts they are built from.

## Verdicts and tones

- A judged value has a tone: `good` / `mid` / `bad`, drawn green / amber / red (`--strong`, `--middling`, `--weak`). A value that
  only informs has none: no dot, no colour.
- The tone is a **dot before the value** (`.mc-box.good::before`…), not a coloured background or a word. A bad value's text is
  tinted toward red as well.
- A table row whose body meets a good or bad condition (Pushkara / Mrityu bhaga) is tinted whole, green or red, with the tone's
  dot before its name, in place of a Yes / No column; the condition is the row's hover.
- An area's or a section's verdict in a word beside its name: Good / Mixed / Weak (Dosha for a dosha area), `toneWord`.

## A value read from several references

- Each reference as `Ve – 1st`: its abbreviation, an en dash with spaces, the value. Its own dot before it, red where the
  reference gives the dosha (or any point), green where not. Side by side in one box (`parts` on the server, `.mc-parts`).
- **Every reference is shown, even at none**, so both partners' boxes have the same parts and line up.
- A total comes first, plain, then the references: Papa samya `9 · Ve – 3 · Mo – 3 · As – 3`.
- Which grahas and bhavas make up each count goes in the hover, not the box.
- Used by: Kuja – wrt ref (Mars's bhava from Ve, Mo, As), Papa samya (malefics from Ve, Mo, As).
- Reasons (why a dosha is cancelled) each lead with their graha, side by side after the verdict: `yes · Ma in Moola ·
  Ju aspect 75%`; a dignity as `Ma in` + the `Dignity` mark (Moola, Own), `Ma exalted ↑`.

## Strengths

- Always a % of the minimum (Shadbala of its required rupas, Bhava Bala of 7 rupas), never raw rupas or virupas; the rupas
  ("4.62 of the 5.5 rupas it needs") on hover.
- Tone by the %: good from 100, middling from 85, weak below (`pctTone`).
- **A graha's strength is a ring, a bhava's is a house**, so the two never read alike: the ring closes at 100% with a darker
  second lap past it; the house fills to its eaves at 100% and into the roof past it, darker. `Strength kind="graha" | "bhava"`
  (MatchingFactors.tsx). No progress bars for strengths.
- Where a column head does not already name it, the measure is written under the %: "Shadbala", "Bhava Bala".
- Other scores show their scale: Vimsopaka `12.3/20`, Vaiseshikamsa `7/16`, Ashta Kuta `24/36`.

## Values in words

- Name what a value is about: `Venus in Taurus` over `2nd bhava`; a bhava as `Taurus · holds Ma Ve` (or `· empty`) over
  `lord Ju in 9th`. Never a bare chip of grahas or a bare sign.
- Signs in full in sentences and factor boxes (Taurus; the chart's own names with Sanskrit or another language); the chart
  abbreviations (Ta) only in charts and tight grid cells.
- Grahas: full name for the subject of a box (Venus), abbreviations for lists in it (Ma Ve, lord Ju). Abbreviations are
  capital + small: Su Mo Ma Me Ju Ve Sa Ra Ke.
- Dignity as `Dignity` (ui.tsx), the same everywhere: ↑ exalted, ↓ debilitated, "Moola" outlined, "Own" on `--here`, "Vg".
- Ordinals level with their number ("2nd", `supOrd`), not raised.

## Tables and boxes

- A factor row: its name, under it in muted small text what it tells of (`1st bhava` / `the body`), its rule on the ⓘ.
  **Every** factor row has that line, the doshas too (`Papa samya` / `malefics from Ve, Mo, As`).
- Girl's column before the boy's, each headed with their age (`WhoAge`).
- **A running dasa goes darker to lighter down its levels**: the running mahadasa solid `--here`, its antardasa about half,
  its pratyantardasa a light wash, paler below (Matching's dasas, `.md-d*`; the Dasas tab's tree in Starlight). The period running
  now keeps its level's shade and is marked by its NOW pill, not by a solid row.
- Every value in a box of one height, bold, one size; inside a box only a measure's caption (Shadbala) is small and muted.
- In the Grahas and Bhavas tabs each group of tables sits in its own box, its name small and uppercase above (`Section`).
- One chart against several (Matching Starred, `Shortlist`): two boxes, Ranking (Ashtakuta, Dashakuta, Kuja, the gravest kuta
  doshas) then Domain, which fills the rest of the half, a row per partner in the same rank order in both so a column reads
  straight down. Scores as small band cards (`.ms-score`, the Overview's colours); each
  kuta's points with its dot. No "best in" counts and no bold leader; the pair shown in the charts is the row in `--here`.
  Every column left-aligned, so its head, each row's dot and each score card's band stack in one vertical line. Domain's
  tabs sit on its rule: All (each domain's verdict: Ashtakuta's and Dashakuta's level, then each area's), Ashtakuta (the 8
  kutas), Dashakuta (the 10 poruthams), then one per area (Doshas … Timing: a column per factor, how the two read on it, its
  verdict last; the partner's value, the fixed chart's and why on hover).
- A page's sub tabs in Starlight sit over its box, not inside it: one size and rule on every page (Home, Dasas, Matching's right
  half, `.match-top` as `.star-tabbar`), the box starting below them. No action buttons in the row beyond a way to another view or its options (Tara matrix, Mundane's calendar
  options), each drawn as Tara matrix: small padding, the tabs' size, centred a little above the rule. A starred list's tab is `★ Starred 3`; a starred chart has ★ after its name in the side's drop-down, and while one side has starred charts the other side's ★ is greyed (one against many, never many against many).
- A cast chart in use (Transit, Tajaka, Tithi Pravesha …) is a solid purple pill, `Tajaka - 2027`, beside the chart's name:
  on the top bar's chart button and on that chart's row in the open charts list (`castLabel` in TopBar.tsx).
- What a column or a value means goes on hover (`data-tip` for an instant tip), not in extra text in the cell.
- A setting whose choices are tables of degrees (Pushkara, Mrityu bhaga, on one page) shows the chosen one's table under it, a column per
  sign (Ar … Pi), the rows that differ in the other choice in `--here` (`choices[].table` in the schema, `ChoiceTable`).
- Dropdowns in Starlight open as an in-page list (`appearance: base-select`), a panel box with no scrollbar, the chosen
  option in `--here`, the arrow a small thin muted chevron (not a solid triangle); a letter key goes to the next option starting with it and cycles (`selectKeys.ts`), never past it.

## Bands

- SAV with the lagna's row: good from 32, weak under 29.
- Ashta Kuta: Excellent 30–36, Good 24–29, Average 18–23, Low under 18 (`RANK_BANDS`).

## Calendars

- A month calendar in Starlight fills its area to the pane's foot (Muhurta's Muhurta sub tab, beside its list): each day
  shows all it can hold (its number and tithi at sunrise, a Maasa that begins that day, the ceremony's best window and grade,
  every observance with its time) and ends in "+n more" when it runs out of room. Clicking a day opens its details in the
  right-half panel (`LoreDialog side`), kept over a refresh, closed by Close, Escape or a click outside it. The arrow keys
  move the picked day (up and down by a week, into the next or last month at the edges), and an open panel follows it;
  Enter opens the panel and Enter again closes it.
- Such a calendar runs by the clock, midnight to midnight: a time is on the date it falls (a ceremony window after midnight on
  the next date's day, "+1" only on an end past midnight), while a day's tithi is the one at its sunrise. The panel says when a
  window runs in full (dates, times, how long), what it is held in, and which panchanga day (sunrise to sunrise) judged it.
- Every day of such a calendar is drawn in full colour, past days too; today alone has a purple border, the picked day a plain
  dark one.

## Finance chart

- The timeframes are H (a day of 5-minute bars), D (a week of 15-minute bars), W (a month of hourly bars), 3M, 6M and Y.
  Time runs in bars: each bar takes the same width, so the nights and weekends a market is shut take no room and the
  candles never bunch; the events, bands and date ticks are placed on the same axis, a session's first tick after a shut
  naming its day. The date ticks' lines through the price are a darker grey than the price's grid, so where a day (or week,
  month) starts reads at a glance.
- One row under the chart: the hovered bar's date and time, then the time zone they are told in (a picker: where it is
  listed, the default, or the user's own; crypto is listed in UTC), its OHLC and volume; then at the row's end the
  Events drop-down (a check for each kind: Sign entry, Eclipse, Retrogression, Combustion, Conjunction, Opposition) and
  the graha chips, all on one line at one height (the grahas scroll sideways when it runs short). The Events list opens
  while the pointer is over it, and a click keeps it open. Every time on the chart (ticks, flags, hovers) follows the
  zone picked.
- The chart uses its whole height: the Signs lane over the price, the price, and lanes under it (Retro next to it, then
  Combust), the date ticks last, so the two periods sit together. Conjunctions and oppositions are no lane: they sit on
  the candles as the Moon's marks do, a conjunction over its candle and an opposition under it, the same gap clear of the
  price around them, moved out past a Moon's mark or another aspect they would touch. Each lane is
  drawn only while its kind is on and has something in view, its name small and uppercase in the price axis's column
  (short enough for it), Retro in its bands' red and the rest in ink; the Events drop-down names them in full (Retrogression, Combustion), in the order they are drawn.
- A sign entry is a flag, a pill with no stem: the graha's abbreviation in its colour, then `→ Vi`, then the date and time
  muted (`17 Sep 07:42`). A conjunction or opposition is an icon with its grahas' names, `Ju ●● Sa`: the two grahas as
  dots in their colours, overlapping for a conjunction, apart on a line for an opposition, each one's abbreviation in its
  colour on its side, the icon centred on the moment; where and when on hover. A period is a
  solid band, retrogression red and combustion black, labelled with its graha's abbreviation only, the lane naming the
  event; a notch at an end that runs past the view. Anything that would touch goes to the next row (row 1 nearest the
  price); a flag drops its time before it gives up its label, and what still has no room is a dot (a thin line for a
  period), hoverable all the same. Each lane takes as many rows as its events need and the price shrinks to make room;
  only when the price would get under 40% of the chart's height do the lanes give up rows (the one with the most first).
  The events are told on hover only, never as text tags under the chart.
- Hovering a period or a sign entry washes its stretch over the price in its colour (a sign entry's: its stay in the
  sign, until the graha's next entry) and writes the price's change across it at the top, `+3.42%`, green or red as the
  % tool's, over all the loaded bars, not only those in view. It starts from the latest open or close at or before the
  stretch: the open of the bar it starts in when that is mid-session, the close before when it starts while the market is
  shut. It ends on the close of the bar it ends in (the last close before, when it ends while the market is shut). The two
  bars it uses each have a purple border round the candle (never a lit column), with a dot in the stretch's colour on the
  price taken (the start's open or close, the end's close).
- The Moon's marks sit straight over their candle, 16px (by default) clear of the highest high around it (the candle, two
  either side, more when they crowd under the mark), and are placed by price, so they move and stretch with the chart and
  never touch a candle; the tithi chosen for above (Purnima by default) over the candles, the one for below (Amavasya)
  under the lowest low around it. Each is a small Moon lit as far as its tithi has come, a fifteenth a tithi: white lit
  part, black dark part, the lit side on the right through the bright half and on the left through the dark (Purnima all
  white, Amavasya all black); the hover gives the % lit. An eclipse goes in place of its Full or New Moon's mark, ringed
  in gold. The Moon's marks show whenever Mo is chosen (there is no Moon phases choice); the eclipses while Eclipse is checked,
  whatever grahas are chosen. Which tithis, the marks' size (Small, Medium, Large: 7, 9, 12px) and their distance from
  the candles (8 to 48px): the chart's settings, the gear beside the % tool. Under them, Conjunctions and oppositions: a
  check for the Moon's conjunctions and one for its oppositions, both on at first; unchecked, that kind is left out
  wherever the Moon is one of its grahas, whatever grahas are chosen (the Moon's phase marks stay). A check, there and in
  the Events list, is its box at the left edge with its name right after it.
- Scrolling zooms the time, and the zoom stays until it is zoomed back out (or another symbol or timeframe is chosen): a
  click on the chart keeps it, as does Line or Candles. Dragging and zooming go by bars, as the axis does: the view is a
  number of bars wide (the timeframe's, counted once on the latest bars, or fewer zoomed in) and a drag moves it a part
  of a bar at a time, once a frame, the bars under the pointer staying under it, at any timeframe; earlier bars are
  fetched before the view reaches them, and their arriving never moves it. The timeframes run into each other: zoomed out past
  one's full width the view goes on in the next one up, showing the same stretch of time; zoomed in narrower than the next
  one down's span (a day for H, a week for D, a month for W, then 3M and 6M), it goes on in that one when Yahoo has its bars
  there, and where it has none the zoom stops at that span: no timeframe zooms in past where the next one would take
  over, so W older than 60 days shows a week of candles at the least and 3M older than two years a month; H, the finest,
  4 bars at the least. Dragged back past the earliest intraday bars Yahoo keeps, it goes on in the next timeframe up that
  has bars there, at that least width when it was narrower (a day of 15-minute bars opens on a week of hourly ones). The view stays as it is while the next timeframe's bars come. Dragged back to the latest bar, it follows
  the live bars again. Picking another timeframe while away from the latest bars (dragged back or zoomed) keeps the place:
  the new timeframe opens centred on the moment in the middle of the view, at its own width (a new symbol starts at the
  latest bars). While away, a round arrow sits at the bottom right of the price (on the chart, not the price axis): a
  click goes back to the latest bars, live, at the timeframe's width. Yahoo keeps 5- and 15-minute bars for 60 days and
  hourly bars for two years: while the view is older than that, those timeframes are greyed (the hover says
  why), and a place older still opens on the earliest bars it keeps. Beside the timeframes, a calendar: a date picked
  centres the view on that day (its noon by the chart's clock), in the timeframe shown if it has bars then, else the finest
  that does.
- The price axis scales by hand, as on trading charts: drag it (or scroll over it) up to stretch the price, down to squeeze
  it; while it is set by hand, dragging the chart moves the price up and down too, and an Auto button at the axis's foot
  (or a double-click on the axis) fits the price again. The scale is kept over a refresh for its symbol and range.
- No lines through the price until something is hovered: then a dashed line at a moment, a light wash over a period, and
  a callout with every time in full (date, time and the zone).

## Feedback

- A small solid purple tab on the right edge, half way down, "Feedback" reading top to bottom, on every page once signed in
  (`Feedback.tsx`). It opens a dialog: name and email side by side (both optional), then the comment; for the admin, the list
  of everyone's feedback instead, newest first, each with its sender's account (name, @username, email, how they sign in,
  joined, last signed in) and its counts in small boxes (Saved, Open, Recent, Shared sent / received, Life facts, Feedback).
- The admin has three views at the top of that dialog, kept over a refresh: Feedback log (the list above), User logs and
  Feedback (the form exactly as everyone else gets it). The log starts with a row of counts, Total, New, On hold, Done, Rejected, each a
  filter (the chosen one ringed in `--here`). Each comment's status is a dot and its word beside its date (amber on hold,
  green done, red rejected, none for new), set by three buttons under it (On hold, Done, Reject; pressing the one it has
  makes it new again). New ones come first, then on hold, then done and rejected, dimmed; newest first within each.
- User logs: a row of totals in small boxes (Accounts, Active sign-ins, Signed in this week, Saved charts), then one card
  per account, the latest signed in first: name, @username, email (✓ when a provider confirmed it), "Admin" for the owner,
  and its boxes Account created, Sign-in (Password or Social sign-in), Still active, Latest sign-in (how long ago, the full
  time in its callout), Saved charts (its own, never the sample charts a new account starts with). A click on a card opens
  its history under it (one at a time, ringed in `--here`, kept over a refresh): newest day first, each day's date, its
  counts in small boxes (Sign-ins, New charts, Saved again, Renamed, Deleted, Shared), then its lines: time, what was done
  (Signed in in the accent, Deleted in red) and to what; a sign-in's how and on what ("Password · Chrome on Mac") muted.
