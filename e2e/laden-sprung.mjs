// Messung (Karte 23B1B90B, Review 83BDF3A9 „Wenn die Inhalte kommen springt es zu doll“): Wie weit springen die
// Bausteine einer Seite, wenn der echte Inhalt den Platzhalter ersetzt? Die Antwort der Seite wird festgehalten, die
// Lage zusammengehöriger Bausteine im Platzhalter gemessen, dann die Antwort freigegeben und dieselben Bausteine im
// fertigen Inhalt gemessen. Der Sprung eines Bausteins ist das Größere aus dem Versatz der Oberkante und der Unterkante
// (in Pixel, nur der sichtbare Teil des Fensters). Nach dem Einfliegen (0,3 s) gemessen, damit die Bewegung der Animation nicht mitzählt.
const P = '[data-testid="platzhalter"]';
const KOPF = 'main h1 >> xpath=../..';

/** Zusammengehörige Bausteine je Ansicht: [Name, Selektor im Platzhalter, Selektor im Inhalt]. `breit`: Rechner (true) oder Handy. */
export const ansichten = ({ versandNr }) => [
  {
    name: 'Übersicht',
    pfad: '',
    api: /\/verwaltung\/api\/uebersicht(\?|$)/,
    platz: `${P}[data-form="kacheln"]`,
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Überschrift „Auf einen Blick“', `${P} h2:text-is("Auf einen Blick")`, 'main h2:text-is("Auf einen Blick")'],
      ['Kacheln', `${P} .grid >> nth=0`, 'main .grid >> nth=0'],
      ['Überschrift „Letzter Versand“', `${P} h2:text-is("Letzter Versand")`, 'main h2:text-is("Letzter Versand")'],
      ['Karte „Letzter Versand“', `${P} h2:text-is("Letzter Versand") + div`, 'main h2:text-is("Letzter Versand") + div'],
      ['Zeile „Heute versendet“', `${P} p.mt-4`, 'main p.mt-4'],
    ],
  },
  {
    // Ohne freigegebenen Newsletter: Die Karte bleibt gleich hoch, die Zeile darunter steht still.
    name: 'Übersicht ohne Versand',
    pfad: '',
    api: /\/verwaltung\/api\/uebersicht(\?|$)/,
    platz: `${P}[data-form="kacheln"]`,
    angepasst: (d) => ({ ...d, letzter_versand: null }),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Kacheln', `${P} .grid >> nth=0`, 'main .grid >> nth=0'],
      ['Karte „Letzter Versand“', `${P} h2:text-is("Letzter Versand") + div`, 'main h2:text-is("Letzter Versand") + div'],
      ['Zeile „Heute versendet“', `${P} p.mt-4`, 'main p.mt-4'],
    ],
  },
  {
    // Mit Warnung (nur wenn etwas nicht stimmt): Die Warnung steht über allem und schiebt den Rest um ihre Höhe nach unten.
    // Das weiß der Platzhalter vorher nicht; gemessen und genannt, aber nicht als Fehler gewertet (`nurMelden`).
    name: 'Übersicht mit Warnung',
    nurMelden: true,
    pfad: '',
    api: /\/verwaltung\/api\/uebersicht(\?|$)/,
    platz: `${P}[data-form="kacheln"]`,
    angepasst: (d) => ({ ...d, warnungen: [{ art: 'mailserver', text: 'Der Mailserver antwortet nicht. Versände bleiben liegen, bis er wieder erreichbar ist.' }] }),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Überschrift „Auf einen Blick“', `${P} h2:text-is("Auf einen Blick")`, 'main h2:text-is("Auf einen Blick")'],
      ['Kacheln', `${P} .grid >> nth=0`, 'main .grid >> nth=0'],
    ],
  },
  {
    name: 'Empfänger',
    pfad: '/empfaenger',
    api: /\/verwaltung\/api\/empfaenger(\?|$)/,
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
  {
    name: 'Einstellungen',
    pfad: '/einstellungen',
    api: /\/verwaltung\/api\/einstellungen(\?|$)/,
    platz: `${P}[data-form="formular"]`,
    angepasst: (d) => ({ ...d, kunde: { ...d.kunde, anmeldeseite: 'https://newsletter.beispielpraxis.example.test/anmeldung' } }),
    anker: (breit) => [
      ['Kopf', KOPF, KOPF],
      ['Karte 1', `${P} section[aria-labelledby="absender"]`, 'main section[aria-labelledby="absender"]'],
      breit
        ? ['Karte 2', `${P} section[aria-labelledby="grenzen"]`, 'main section[aria-labelledby="grenzen"]']
        : ['Karte 2 (darunter)', `${P} section[aria-labelledby="grenzen"]`, 'main section[aria-labelledby="grenzen"]'],
    ],
  },
  {
    name: 'Personen',
    pfad: '/personen',
    api: /\/verwaltung\/api\/benutzer(\?|$)/,
    platz: `${P}[data-form="liste"]`,
    // Mit nur einer Person (der eigenen) gäbe es keine Nachbarkarte; die Reihe ist so hoch wie die höchste Karte. Drei
    // erfundene Personen dazu, wie auf einer echten Seite.
    angepasst: (d) => ({
      ...d,
      benutzer: [
        ...d.benutzer,
        ...[2, 3, 4].map((id) => ({
          id: 1000 + id,
          name: `Beispielperson ${id}`,
          email: `person${id}@example.test`,
          gesperrt: false,
          eingerichtet: true,
          gruppen: ['Adresspflege'],
          sperrbar: true,
          sperr_grund: null,
          angelegt: '2026-12-14T10:00:00',
          letzte_anmeldung: '2026-12-14T10:00:00',
          kunden: 1,
          superadmin: false,
        })),
      ],
    }),
    anker: () => [
      ['Kopf', KOPF, KOPF],
      ['Karte 1', `${P} ul.grid > li:nth-child(1)`, 'main ul.grid > li:nth-child(1)'],
      // Die dritte Karte liegt bei zwei Spalten in der zweiten Reihe und zeigt, ob sich Höhenunterschiede summieren.
      ['Karte 3', `${P} ul.grid > li:nth-child(3)`, 'main ul.grid > li:nth-child(3)'],
    ],
  },
  {
    name: 'Mail-Vorschau',
    pfad: `/versaende/${versandNr}`,
    api: /\/verwaltung\/api\/versaende\/vorschau(\?|$)/,
    platz: `${P}[data-form="vorschau"]`,
    scroll: '#vorschau-titel', // die Vorschau liegt unter dem Formular: so scrollen, dass man sie sieht
    fertig: (p) => p.frameLocator('iframe[title^="Vorschau der Mail"]').locator('body').waitFor(),
    anker: () => [
      ['Kopfzeile der Vorschau (Titel, Reiter)', '#vorschau-titel >> xpath=..', '#vorschau-titel >> xpath=..'],
      ['Von / Betreff', `${P} [data-platz="von"]`, 'section[aria-labelledby="vorschau-titel"] dl'],
      ['Hinweiszeile', `${P} [data-platz="hinweis"]`, 'section[aria-labelledby="vorschau-titel"] p[role="status"]'],
      ['Rahmen der Mail', `${P} .rounded-lg`, 'section[aria-labelledby="vorschau-titel"] div.overflow-x-auto'],
      ['Schlusszeile', 'section[aria-labelledby="vorschau-titel"] > p:last-child', 'section[aria-labelledby="vorschau-titel"] > p:last-child'],
    ],
  },
];

/**
 * Misst eine Ansicht. `breit`: Rechner. Liefert je Baustein Lage im Platzhalter und im Inhalt und den Sprung;
 * fehlt ein Baustein in einem der beiden Zustände, steht `fehlt` darin.
 */
export async function messen(p, BASE, a, breit) {
  const lage = async (sel) => {
    const l = p.locator(sel).first();
    if (!(await l.count())) return null;
    const b = await l.boundingBox();
    // Nur der sichtbare Teil zählt: Was unterhalb des Fensters liegt, kann nicht springen.
    const sicht = (y) => Math.round(Math.min(Math.max(y, 0), hoehe) * 10) / 10;
    if (b && process.env.SPRUNG_DEBUG) console.log(`  LAGE ${sel}: x ${b.x} breite ${b.width} höhe ${b.height} Kinder ${JSON.stringify(await l.evaluate((e) => [...e.children].map((c) => Math.round(c.getBoundingClientRect().height))))} | ${(await l.innerText()).replace(/\s+/g, ' ').slice(0, 400)}`);
    return b && { oben: sicht(b.y), unten: sicht(b.y + b.height) };
  };
  const hoehe = p.viewportSize().height;
  const hinscrollen = () =>
    p.evaluate((sel) => (sel ? document.querySelector(sel)?.scrollIntoView({ block: 'start' }) : window.scrollTo(0, 0)), a.scroll ?? null);
  let frei;
  const tor = new Promise((ok) => (frei = ok));
  const halten = async (r) => {
    await tor;
    if (!a.angepasst && !process.env.SPRUNG_DEBUG) return void (await r.continue().catch(() => {}));
    // Die Länge von Adressen hängt von der Umgebung ab (Port, Host): Mit einer festen, echten Adressen ähnlichen Länge
    // ist die Messung wiederholbar.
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
    await p.goto(`${BASE}/verwaltung${a.pfad}`);
    await p.locator(a.platz).first().waitFor();
    await hinscrollen();
    await p.waitForTimeout(500); // Einfliegen (0,3 s) ist vorbei
    vorher = [];
    for (const [, platz] of anker) vorher.push(await lage(platz));
  } finally {
    frei();
  }
  // Erst nach dem Eintreffen der Antwort wieder freigeben: Sonst reicht Playwright sie selbst durch, bevor sie angepasst ist.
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
    else zeilen.push({ name, vorher: v, nachher, sprung: Math.max(Math.abs(v.oben - nachher.oben), Math.abs(v.unten - nachher.unten)) });
  }
  return zeilen;
}

export const tabelle = (titel, zeilen) =>
  [`  ${titel}`]
    .concat(
      zeilen.map((z) =>
        z.fehlt
          ? `    ${z.name.padEnd(40)} fehlt ${z.fehlt}`
          : `    ${z.name.padEnd(40)} ${String(z.vorher.oben).padStart(7)}–${String(z.vorher.unten).padEnd(7)} → ${String(z.nachher.oben).padStart(7)}–${String(z.nachher.unten).padEnd(7)} Sprung ${z.sprung} px`,
      ),
    )
    .join('\n');
