// Measurement (card 23B1B90B, review 83BDF3A9 „Wenn die Inhalte kommen springt es zu doll“): how far do the
// building blocks of a page jump when the real content replaces the placeholder? The answer for the page is held back,
// the position of related blocks is measured in the placeholder, then the answer is let through and the same blocks
// are measured in the finished content. The jump of a block is the larger of the offset of its top and bottom edge
// (in pixels, only the visible part of the window). Measured after the fly-in (0.3 s), so the animation does not count.
const P = '[data-testid="platzhalter"]';
const KOPF = 'main h1 >> xpath=../..';
const WARNUNG_UNZUSTELLBAR = { art: 'unzustellbar', text: '2 Empfänger sind zurzeit nicht erreichbar.' };
const WARNUNG_WARTET = { art: 'wartet', text: 'Der Versand „Newsletter Dezember“ wartet. Die Freigabe fehlt noch, der Versand läuft danach von selbst weiter.', versand: 1 };

/** Blocks per view: [name, selector in the placeholder, selector in the content]. `breit`: computer (true) or phone. */
export const ansichten = ({ versandNr }) => [
  {
    name: 'Übersicht',
    pfad: '',
    api: /\/admin\/api\/overview(\?|$)/,
    platz: `${P}[data-form="kacheln"]`,
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Überschrift „Auf einen Blick“', `${P} h2:text-is("Auf einen Blick")`, 'main h2:text-is("Auf einen Blick")'],
      ['Kacheln', `${P} .grid >> nth=0`, 'main .grid >> nth=0'],
      ['Überschrift „Letzter Versand“', `${P} h2:text-is("Letzter Versand")`, 'main h2:text-is("Letzter Versand")'],
      ['Karte „Letzter Versand“', `${P} [data-testid="last-send"]`, 'main [data-testid="last-send"]'],
      ['Zeile „Heute versendet“', `${P} [data-testid="today-line"]`, 'main [data-testid="today-line"]'],
    ],
  },
  {
    // Without a released newsletter: the card keeps its height, the line below stays still.
    name: 'Übersicht ohne Versand',
    pfad: '',
    api: /\/admin\/api\/overview(\?|$)/,
    platz: `${P}[data-form="kacheln"]`,
    angepasst: (d) => ({ ...d, letzter_versand: null }),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Kacheln', `${P} .grid >> nth=0`, 'main .grid >> nth=0'],
      ['Karte „Letzter Versand“', `${P} [data-testid="last-send"]`, 'main [data-testid="last-send"]'],
      ['Zeile „Heute versendet“', `${P} [data-testid="today-line"]`, 'main [data-testid="today-line"]'],
    ],
  },
  ...[
    ['einer Warnung', [WARNUNG_UNZUSTELLBAR]],
    ['zwei Warnungen', [WARNUNG_UNZUSTELLBAR, WARNUNG_WARTET]],
  ].map(([titel, warnungen]) => ({
    // Warnings are the normal case in live operation (a single undeliverable recipient already raises one). The
    // placeholder
    // does not know of them beforehand: they stand as one line at the top, which the placeholder already has as well
    // („Keine Hinweise“): nothing moves.
    name: `Übersicht mit ${titel}`,
    pfad: '',
    api: /\/admin\/api\/overview(\?|$)/,
    platz: `${P}[data-form="kacheln"]`,
    angepasst: (d) => ({ ...d, warnungen }),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Überschrift „Auf einen Blick“', `${P} h2:text-is("Auf einen Blick")`, 'main h2:text-is("Auf einen Blick")'],
      ['Kacheln', `${P} .grid >> nth=0`, 'main .grid >> nth=0'],
      ['Überschrift „Letzter Versand“', `${P} h2:text-is("Letzter Versand")`, 'main h2:text-is("Letzter Versand")'],
      ['Karte „Letzter Versand“', `${P} [data-testid="last-send"]`, 'main [data-testid="last-send"]'],
      ['Zeile „Heute versendet“', `${P} [data-testid="today-line"]`, 'main [data-testid="today-line"]'],
    ],
  })),
  {
    name: 'Empfänger',
    pfad: '/recipients',
    api: /\/admin\/api\/recipients(\?|$)/,
    platz: `${P}[data-form="tabelle"]`,
    anker: (breit) => [
      ['Kopf', KOPF, KOPF],
      ['Zahl der Empfänger', `${P} > :nth-child(1)`, 'main p[aria-live="polite"]'],
      breit
        ? ['Tabelle', `${P} > div.hidden`, 'main div.overflow-hidden.rounded-xl']
        : ['Liste', `${P} > div.flex-col`, 'main ul.flex-col'],
      breit
        ? ['Erste Zeile', `${P} .grid.border-t >> nth=0`, 'main tbody tr >> nth=0']
        : ['Erste Karte', `${P} div.flex-col > div.rounded-xl >> nth=0`, 'main ul.flex-col li >> nth=0'],
    ],
  },
  // Settings with the data as the server delivers it (not adapted to the placeholder), and with very
  // short and very long values: the placeholder does not know the length of address, name and sender beforehand.
  ...[
    ['', null],
    [', kurze Werte', (d) => ({ ...d, absender: '', rueckmeldung_an: 1, kunde: { ...d.kunde, name: 'A', anmeldeseite: 'https://a.example.test/' } })],
    [
      ', lange Werte',
      (d) => ({
        ...d,
        absender: 'Beispielpraxis Newsletter und Neuigkeiten für alle Patientinnen und Patienten <newsletter@beispielpraxis-mit-langem-namen.example.test>',
        rueckmeldung_an: 3,
        kunde: {
          ...d.kunde,
          name: 'Beispielpraxis für Allgemeinmedizin und Naturheilkunde mit langem Namen',
          anmeldeseite: 'https://newsletter.beispielpraxis-mit-langem-namen.example.test/anmeldung/mit/einem/sehr/langen/pfad/fuer/den/test',
        },
      }),
    ],
  ].map(([titel, angepasst]) => ({
    name: `Einstellungen${titel}`,
    pfad: '/settings/sending',
    api: /\/admin\/api\/settings(\?|$)/,
    platz: `${P}[data-form="formular"]`,
    ...(angepasst ? { angepasst } : {}),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Karte', `${P} section[aria-labelledby="grenzen"]`, 'main section[aria-labelledby="grenzen"]'],
      ...['Absender', 'Zustellversuche je Mail'].map((z) => [`Zeile „${z}“`, `${P} dt:text-is("${z}") + dd`, `main dt:text-is("${z}") + dd`]),
    ],
  })),
  ...[
    // With the one person there is on a fresh setup, and with several people.
    ['', null],
    [
      ', mehrere Personen',
      (d) => ({
        ...d,
        benutzer: [
          ...d.benutzer,
          ...[2, 3, 4].map((id) => ({
            id: 1000 + id,
            name: `Beispielperson ${id}`,
            email: `person${id}@example.test`,
            gesperrt: false,
            eingerichtet: true,
            roles: ['Adresspflege'],
            sperrbar: true,
            sperr_grund: null,
            angelegt: '2026-12-14T10:00:00',
            letzte_anmeldung: '2026-12-14T10:00:00',
            kunden: 1,
            superadmin: false,
          })),
        ],
      }),
    ],
  ].map(([titel, angepasst]) => ({
    name: `Personen${titel}`,
    pfad: '/people',
    api: /\/admin\/api\/users(\?|$)/,
    platz: `${P}[data-form="liste"]`,
    ...(angepasst ? { angepasst } : {}),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Karte 1', `${P} ul.grid > li:nth-child(1)`, 'main ul.grid > li:nth-child(1)'],
      // With two columns the third card is in the second row and shows whether height differences add up.
      ['Karte 3', `${P} ul.grid > li:nth-child(3)`, 'main ul.grid > li:nth-child(3)', true],
    ],
  })),
  // The sender as the server delivers it, and one whose name and address do not fit side by side in a narrow preview
  // column: whether it wraps must not depend on the font (CI sets text wider than the Mac).
  ...[
    ['', null],
    [', langer Absender', (d) => ({ ...d, absender: 'Beispielpraxis Neuigkeiten <newsletter@example.test>' })],
  ].map(([titel, angepasst]) => ({
    name: `Mail-Vorschau${titel}`,
    ...(angepasst ? { angepasst } : {}),
      pfad: `/drafts/${versandNr}`,
      api: /\/admin\/api\/campaigns\/preview(\?|$)/,
      platz: `${P}[data-form="vorschau"]`,
      // In the editor the preview is under „Vorschau“ (below 1280 px) or beside the HTML (from 1280 px).
      oeffnen: async (p) => {
        const art = p.getByRole('group', { name: 'Art' });
        await art.getByRole('button', { name: p.viewportSize().width < 1280 ? 'Vorschau' : 'HTML', exact: true }).click();
      },
      // Below that the preview is under the form (scroll so that it is visible); from 1280 px it stands beside it and
      // sticks.
      scroll: (breite) => (breite < 1280 ? '#vorschau-titel' : null),
      fertig: (p) => p.frameLocator('iframe[title^="Vorschau der Mail"]').locator('body').waitFor(),
      anker: () => [
        ['Kopfzeile der Vorschau (Titel, Reiter)', '#vorschau-titel >> xpath=..', '#vorschau-titel >> xpath=..'],
        ['Von / Betreff', `${P} [data-platz="von"]`, 'section[aria-labelledby="vorschau-titel"] dl'],
        ['Hinweiszeile', `${P} [data-platz="hinweis"]`, 'section[aria-labelledby="vorschau-titel"] p[role="status"]'],
        ['Rahmen der Mail', `${P} .rounded-lg`, 'section[aria-labelledby="vorschau-titel"] div.overflow-x-auto'],
        ['Schlusszeile', 'section[aria-labelledby="vorschau-titel"] > p:last-child', 'section[aria-labelledby="vorschau-titel"] > p:last-child'],
      ],
  })),
];

/**
 * Measures one view. `breit`: computer. Returns per block its position in placeholder and content and the jump;
 * if a block is missing in one of the two states, it says `fehlt`.
 */
export async function messen(p, BASE, a, breit) {
  const lage = async (sel) => {
    const l = p.locator(sel).first();
    if (!(await l.count())) return null;
    // Visible box only: what lies below the window or is cut off by a scrolling area cannot jump.
    const b = await l.evaluate((e) => {
      const r = e.getBoundingClientRect();
      if (!r.width && !r.height) return null;
      let { top, bottom } = r;
      for (let a = e.parentElement; a && a !== document.body; a = a.parentElement) {
        if (getComputedStyle(a).overflowY === 'visible') continue;
        const c = a.getBoundingClientRect();
        top = Math.min(Math.max(top, c.top), c.bottom);
        bottom = Math.max(Math.min(bottom, c.bottom), c.top);
      }
      return { x: r.x, width: r.width, y: top, height: bottom - top };
    });
    const sicht = (y) => Math.round(Math.min(Math.max(y, 0), hoehe) * 10) / 10;
    if (b && process.env.SPRUNG_DEBUG) console.log(`  LAGE ${sel}: x ${b.x} breite ${b.width} höhe ${b.height} Kinder ${JSON.stringify(await l.evaluate((e) => [...e.children].map((c) => Math.round(c.getBoundingClientRect().height))))} | ${(await l.innerText()).replace(/\s+/g, ' ').slice(0, 400)}`);
    return b && { oben: sicht(b.y), unten: sicht(b.y + b.height) };
  };
  const hoehe = p.viewportSize().height;
  const hinscrollen = () =>
    p.evaluate(
      (sel) => (sel ? document.querySelector(sel)?.scrollIntoView({ block: 'start' }) : window.scrollTo(0, 0)),
      (typeof a.scroll === 'function' ? a.scroll(p.viewportSize().width) : a.scroll) ?? null,
    );
  let frei;
  const tor = new Promise((ok) => (frei = ok));
  const halten = async (r) => {
    await tor;
    if (!a.angepasst && !process.env.SPRUNG_DEBUG) return void (await r.continue().catch(() => {}));
    // Without `angepasst` the data counts as the server delivers it; with `angepasst`, values the placeholder does not
    // know.
    const antwort = await r.fetch().catch(() => null);
    if (!antwort) return;
    if (process.env.SPRUNG_DEBUG) console.log(`ANTWORT ${a.name}: ${JSON.stringify(await antwort.json())}`);
    const inhalt = JSON.stringify(a.angepasst ? a.angepasst(await antwort.json()) : await antwort.json());
    await r
      .fulfill({ status: antwort.status(), headers: { ...antwort.headers(), 'content-length': String(Buffer.byteLength(inhalt)) }, body: inhalt })
      .catch((e) => process.env.SPRUNG_DEBUG && console.log(`FULFILL-FEHLER ${e.message}`));
  };
  await p.route(a.api, halten);
  const anker = a.anker(breit);
  let vorher;
  try {
    await p.goto(`${BASE}/admin${a.pfad}`);
    // First the page itself: the placeholder of the still loading session also has the shape „liste“, but no heading.
    await p.locator('main h1').first().waitFor();
    await (a.oeffnen?.(p) ?? Promise.resolve());
    await p.locator(a.platz).first().waitFor();
    await hinscrollen();
    await p.waitForTimeout(500); // fly-in (0.3 s) is over
    vorher = [];
    for (const [, platz] of anker) vorher.push(await lage(platz));
  } finally {
    frei();
  }
  // Release only after the answer has arrived: otherwise Playwright passes it through itself before it is adapted.
  await p.locator(a.platz).first().waitFor({ state: 'detached' });
  await p.unroute(a.api, halten);
  await (a.fertig?.(p) ?? Promise.resolve());
  await hinscrollen();
  await p.waitForTimeout(400);
  const zeilen = [];
  for (const [i, [name, , inhalt, nurWennDa]] of anker.entries()) {
    const nachher = await lage(inhalt);
    const v = vorher[i];
    if (nurWennDa && !nachher) continue;
    if (!v || !nachher) zeilen.push({ name, fehlt: !v ? 'im Platzhalter' : 'im Inhalt' });
    else {
      const sprung = Math.max(Math.abs(v.oben - nachher.oben), Math.abs(v.unten - nachher.unten));
      // A jump names the content that caused it, so a failure in the CI font can be read from the log alone.
      const text = sprung > 2 ? (await p.locator(inhalt).first().innerText()).replace(/\s+/g, ' ').slice(0, 160) : undefined;
      zeilen.push({ name, vorher: v, nachher, sprung, text });
    }
  }
  return zeilen;
}

export const tabelle = (titel, zeilen) =>
  [`  ${titel}`]
    .concat(
      zeilen.map((z) =>
        z.fehlt
          ? `    ${z.name.padEnd(40)} fehlt ${z.fehlt}`
          : `    ${z.name.padEnd(40)} ${String(z.vorher.oben).padStart(7)}–${String(z.vorher.unten).padEnd(7)} → ${String(z.nachher.oben).padStart(7)}–${String(z.nachher.unten).padEnd(7)} Sprung ${z.sprung} px${z.text ? `  [${z.text}]` : ''}`,
      ),
    )
    .join('\n');
