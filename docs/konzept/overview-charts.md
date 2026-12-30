# Concept: charts in the overview

Card 94A74FE8 (HITL 20.12., item 9). As of 20.12.2026. **Concept only, it is built after your yes.** Thought together
with concept 10 (tiles/widgets, card 6333E12A): every chart is a tile there. The images are sketches with
invented example data.

## In short

- **Three charts to start with**, all from data the system already has:
  1. **Subscribed recipients** over time (line).
  2. **New signups and unsubscriptions per month** (columns, two colours).
  3. **Latest sends: delivered and failed** (bar per send).
- **Time range** at the top: 30 Tage | 12 Monate (in the large view also „Alles“).
- A click on a chart opens the **large view** with exact figures on hover and a table to copy from.
- No open or click rates: the system deliberately does not count who opens a mail.

## Questions for you

1. **These three charts** to start with? Recommendation: yes. Further ones (e.g. origin of signups by form) as a tile
   later.
2. **Opens and clicks** stay uncounted? Recommendation: yes (data protection, no tracking pixels). If you want them, that becomes
   its own concept with a consent question.

## What exists today

Overview with four figures (subscribed, unconfirmed, unsubscribed, undeliverable), last send with delivery rate and
unsubscribe rate, „heute versendet“, warnings and „Noch offen“. No development over time.

The data for it is there: signup, confirmation and unsubscribe time per address, deliveries per send with state,
bounces.

## What it looks like

![Figure 9.1](../../target/concept-images/9-1-uebersicht-desktop-hell.png)

*Figure 9.1 · Overview with the three charts as tiles (desktop 1280 × 800). Notices such as „DNS-Eintrag fehlt“ are
in one line at the very top. Check here: are the charts readable without explanation?*

| 9.1 desktop dark | 9.1 phone light | 9.1 phone dark |
|---|---|---|
| ![](../../target/concept-images/9-1-uebersicht-desktop-dunkel.png) | ![](../../target/concept-images/9-1-uebersicht-phone-hell.png) | ![](../../target/concept-images/9-1-uebersicht-phone-dunkel.png) |

![Figure 9.2](../../target/concept-images/9-2-detail-desktop-hell.png)

*Figure 9.2 · Large view „Angemeldete Empfänger“: hovering over September marks the month with a line and a dot, the
figures are next to it without covering the line. Check here: are the exact figures easy to read this way?*

| 9.2 desktop dark | 9.2 phone light | 9.2 phone dark |
|---|---|---|
| ![](../../target/concept-images/9-2-detail-desktop-dunkel.png) | ![](../../target/concept-images/9-2-detail-phone-hell.png) | ![](../../target/concept-images/9-2-detail-phone-dunkel.png) |

Dark and phone versions are below figures 9.1 and 9.2: the colours are chosen specifically for dark and checked for
colour vision deficiency, every series additionally has a label. The line has no area below it, because the
axis does not start at 0; an area would show growth larger than it is.

## Rejected variant

Rejected: one large chart with all series and two axes (subscribers left, signups per month right). Two
axes invite wrong comparisons and are unreadable on the phone. Also rejected: a ready-made
chart library. For three simple charts SVG is enough; a library would bring a lot of code and its own colours.

## States

| State | Behaviour |
|---|---|
| New customer without data | tile stays, instead of empty axes a sentence with the next step (figure 9.3) |
| Little data (e.g. 2 months) | chart shows only the existing months, no invented zeros before them |
| Loading | placeholders in the shape of the tiles and charts (figure 9.4) |
| Error | in the affected tile: „Die Zahlen konnten nicht geladen werden“ with „Erneut versuchen“; other tiles stay |
| Without the right | send chart only with `versand.lesen`, otherwise not at all (no empty space) |

![Figure 9.3](../../target/concept-images/9-3-neu-desktop-hell.png)

*Figure 9.3 · New customer without data. Check here: are the sentences instead of empty axes helpful?*

| 9.3 desktop dark | 9.3 phone light | 9.3 phone dark |
|---|---|---|
| ![](../../target/concept-images/9-3-neu-desktop-dunkel.png) | ![](../../target/concept-images/9-3-neu-phone-hell.png) | ![](../../target/concept-images/9-3-neu-phone-dunkel.png) |

![Figure 9.4](../../target/concept-images/9-4-laden-desktop-dunkel.png)

*Figure 9.4 · Loading with placeholders, dark. Check here: does nothing jump when the figures arrive?*

| 9.4 desktop light | 9.4 phone light | 9.4 phone dark |
|---|---|---|
| ![](../../target/concept-images/9-4-laden-desktop-hell.png) | ![](../../target/concept-images/9-4-laden-phone-hell.png) | ![](../../target/concept-images/9-4-laden-phone-dunkel.png) |

## Technology

- **One endpoint** `GET /verwaltung/api/overview/series?range=30d|12m|all` delivers the series; computed in SQL per day or
  month from `contacts` and deliveries, no new counter, no new table. Subscribed on the cut-off date = signed up and
  confirmed by then, not unsubscribed by then.
- Charts as plain SVG in own Svelte components, without a new library (today no chart library is
  included). Every graphic has a text for screen readers and the table.
- MCP: `overview` delivers figures and series (today the assistant cannot read the overview).
- Rights: like the overview (`kontakte.lesen`); the send tile needs `versand.lesen`.
- Tests: Rust test of the series with fixed data (cut-off dates, unsubscription, move to another customer); E2E in the browser: chart,
  large view and table show the same figures as the API.
