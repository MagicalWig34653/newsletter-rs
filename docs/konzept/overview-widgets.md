# Concept: overview made of freely arrangeable tiles (widgets)

Card 6333E12A (HITL 20.12., item 10). As of 20.12.2026. **Concept only, it is built after your yes.** Thought together
with concept 9 (charts, card 94A74FE8). The images are sketches with invented example data.

## In short

- The overview consists of **tiles** in a grid with four columns (phone: two or one).
- Button **„Anpassen“**: drag tiles (with keyboard: „nach vorn/nach hinten“), size **S / M / L** (1, 2 or 4 columns),
  remove with ×, **„Kachel hinzufügen“** from a catalogue, „Auf Standard zurücksetzen“.
- **Warnings always stay at the top**, summarised in **one line** („2 Hinweise: 1 DNS-Eintrag fehlt · 9 Adressen
  unzustellbar · Ansehen“), and cannot be hidden (otherwise one overlooks e.g. a missing mail server).
  „Ansehen“ expands the list.
- **Overview without scrolling:** the default fits entirely on the screen on a desktop (1280 × 800) (figure 9.1). Because the
  warnings need only one line, this stays so when there are some. Whoever adds more tiles than fit
  sees, while adjusting, the sentence „Passt nicht mehr ohne Scrollen auf den Bildschirm“ and can make tiles smaller.
- Saved **per person and customer** on the server, so the same on all devices.

## Questions for you

1. Save **per person** (everyone arranges for themselves)? Recommendation: yes. A default for all applies until someone adjusts.
2. **Warnings fixed at the top**, not removable? Recommendation: yes.
3. **Catalogue to start with** as below? Recommendation: yes; further tiles come with later features.

## Catalogue to start with

| Tile | Size | Source |
|---|---|---|
| Figures: subscribed, unconfirmed, unsubscribed, undeliverable (one tile each) | S | already there today |
| Last send with delivery and unsubscribe rate | M | already there today |
| Running send with progress and „Anhalten“ | S | stop function (257A678E) |
| Drafts in progress (number, „bereit zur Freigabe“) | S | concept 5 |
| Subscribed recipients, signups/unsubscriptions, latest sends | M/L | concept 9 |
| Newest entries in the audit log | M | concept 11 |
| State of the domains (DNS complete?) | S | concept 12 |
| Sent today / limits of the mail server | S | already there today (line below the figures) |

Each tile only appears if the person has the right for it; without the right no empty space remains.

## What it looks like

![Figure 10.1](../../target/concept-images/10-1-anpassen-desktop-hell.png)

*Figure 10.1 · „Anpassen“: every tile, also every figure, has its own bar at the top with handle, size and ×, above the title
instead of on it. On the phone ↑ ↓ replace the handle (dragging is fiddly there). Check here: is it clear how to move,
change the size and reset?*

| 10.1 desktop dark | 10.1 phone light | 10.1 phone dark |
|---|---|---|
| ![](../../target/concept-images/10-1-anpassen-desktop-dunkel.png) | ![](../../target/concept-images/10-1-anpassen-phone-hell.png) | ![](../../target/concept-images/10-1-anpassen-phone-dunkel.png) |

The normal view is figure 9.1 (concept 9).

![Figure 10.2](../../target/concept-images/10-2-katalog-desktop-hell.png)

*Figure 10.2 · „Kachel hinzufügen“: the catalogue from the top, existing tiles are marked. Check here: are the names understandable
without explanation?*

| 10.2 desktop dark | 10.2 phone light | 10.2 phone dark |
|---|---|---|
| ![](../../target/concept-images/10-2-katalog-desktop-dunkel.png) | ![](../../target/concept-images/10-2-katalog-phone-hell.png) | ![](../../target/concept-images/10-2-katalog-phone-dunkel.png) |

## Rejected variant and states

Rejected: a free grid with arbitrary pixel sizes as in Grafana. Too fiddly for an overview with a good ten tiles,
not operable on the phone. S/M/L in a fixed grid is enough.

| State | Behaviour |
|---|---|
| All tiles removed | sentence „Ihre Übersicht ist leer“ with „Kachel hinzufügen“ and „Auf Standard zurücksetzen“; warnings are still at the top |
| Saving the arrangement fails | notice „Anordnung nicht gespeichert“, „Erneut versuchen“; the view stays as dragged |
| Tile without the right (after a change of rights) | drops out silently, comes back with the right in the same place |
| Phone | one or two columns, order as on the desktop; „Anpassen“ with buttons ↑ ↓ instead of dragging (figure 10.1 phone) |

## Technology

- Table `overview_layouts` (person, customer, JSON with tile identifier, size, order), migration only additive.
  Unknown identifiers are skipped, new tiles do not land unasked in an adjusted overview.
- Every tile is a Svelte component with identifier and right; the overview only reads the layout and the existing
  endpoints (`uebersicht`, `overview/series`). No second source of figures.
- MCP: `overview` (concept 9) reads figures; `overview_layout` reads and sets one's own arrangement (identifier, size,
  order), so that the assistant can carry out e.g. „zeig mir die Versände oben“.
- Tests: E2E adjust → reload → same arrangement; without `versand.lesen` no send tiles; reset.

## Build order

Together with concept 9: first the tiles with a fixed default (today's contents plus charts), then „Anpassen“.
