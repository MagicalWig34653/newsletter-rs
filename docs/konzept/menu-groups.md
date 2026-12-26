# Concept: grouping menu entries (card 9F055689)

As of 22.12.2026. **A (fixed groups) is what was built**, accepted by Lino on 22.12. B was not built; the
variants and images below are the state of the proposal.

## Starting point

The menu has 16 entries under two headings („Newsletter“ with 10, „Verwaltung“ with 6). Already on a
laptop (1280 × 800) it does not fit: 716 px of menu in 609 px of space, the last three entries (Server, Protokoll, Einstellungen) are only visible after scrolling.

## Groups (the same in both variants)

| Group | Entries |
|---|---|
| (without heading) | Übersicht |
| Adressen | Empfänger, Tags, Formulare, Import |
| E-Mails | Entwürfe, Versände, Vorlagen, Medien, Mails an Leser |
| Verwaltung | Personen & Rechte, Mailserver, Newsletter, Server, Protokoll, Einstellungen |

- Every group has at least three entries that belong together. „Übersicht“ stands alone at the top.
- The heading „Newsletter“ is dropped: it only repeats the name at the top left.
- Pages, addresses and rights stay unchanged. Every entry still appears exactly once in the menu.
- Whoever sees nothing in a group because of their rights does not see the heading either (as today). If only
  one or two entries remain, the heading is still above them.

## Variants

**A: fixed groups.** Only new headings, nothing to click. Everything is always there; on the laptop you still have to
scroll (754 px in 609 px).

**B: collapsible groups.** The heading is a button with an arrow.

- On the first visit everything is open, nothing is hidden.
- The browser remembers the choice (as with the collapsed sidebar).
- If a page from a collapsed group is opened (link, bookmark), the group opens.
- Operable with mouse, finger and keyboard; on the phone the headings are as tall as the entries (40 px).
- If you collapse the group of the currently open page, its heading stays highlighted (as otherwise the open
  entry), so that you know where you are. The page itself stays open.
- If the sidebar is collapsed to the icon strip, it always shows all 16 icons with separators, even
  when groups are collapsed. Expanding the bar again, the groups are collapsed as before.
- With „Adressen“ and „Verwaltung“ collapsed, the menu fits on the laptop without scrolling (609 px in 609 px).

**Drawbacks of B:**

- A collapsed entry costs one more click.
- On the first visit everything is open and the menu, at 760 px, is even slightly taller than with A (754 px): on the laptop you have to
  scroll or collapse yourself. Whoever never collapses just has one more button per heading.
- The choice applies per browser, not per person: on a second device everything is open again.

**Recommendation: B.** Whoever only writes mails collapses the rest; whoever wants to see everything notices no difference from A.

## Images

Real UI with invented data; the new menu in it is a prototype in the browser, not product code.

### Desktop

![Desktop light: today and A](../bilder/menu-groups-concept/desktop-hell-1.webp)

![Desktop light: B open and B collapsed](../bilder/menu-groups-concept/desktop-hell-2.webp)

![Desktop dark: today and A](../bilder/menu-groups-concept/desktop-dunkel-1.webp)

![Desktop dark: B open and B collapsed](../bilder/menu-groups-concept/desktop-dunkel-2.webp)

### Phone

![Phone light: today and A](../bilder/menu-groups-concept/phone-hell-1.webp)

![Phone light: B open and B collapsed](../bilder/menu-groups-concept/phone-hell-2.webp)

![Phone dark: today and A](../bilder/menu-groups-concept/phone-dunkel-1.webp)

![Phone dark: B open and B collapsed](../bilder/menu-groups-concept/phone-dunkel-2.webp)

### Whole window with B

![Window light](../bilder/menu-groups-concept/window-hell.webp)

![Window dark](../bilder/menu-groups-concept/window-dunkel.webp)

### Icon strip

![Strip light](../bilder/menu-groups-concept/strip-hell.webp)
![Strip dark](../bilder/menu-groups-concept/strip-dunkel.webp)

### Group of the open page collapsed

![Desktop and phone, light and dark](../bilder/menu-groups-concept/current-group.webp)

To regenerate: `npm run build` in `frontend/`, then `docs/konzept/menu-groups-mockups.sh`. The script first clicks through B
(collapse, reload, keyboard, group of the open page, icon strip, open a page in a collapsed group) and aborts on deviations.

## Implementation

`navigation.ts` (groups and order) and `Shell.svelte` (headings), browser test in `e2e/layout.mjs` and
`e2e/access.mjs`. No server or database change. The scripts that draw concept images with their own menu
(`mockup-lib.mjs`) are not updated: they show the state of their concept.
