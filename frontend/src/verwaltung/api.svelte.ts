// Interface to the administration API: session, CSRF token, simple navigation.
import { tick } from 'svelte';
import { viewsOf } from './navigation';
import { withSlide } from './navigation-transition';
import { confirmDrop, leftDrafts, mayDropLeftDrafts } from './left-drafts.svelte';

export type Benutzer = {
  id: number;
  email: string;
  name: string;
  gesperrt: boolean;
  /** Locked because the person was removed from their only customer. */
  removed?: boolean;
  letzte_anmeldung: string | null;
  angelegt: string;
  eingerichtet: boolean;
  statistics_level?: 'simple' | 'detailed';
  roles: string[];
  group_roles: string[];
  /** In the list of people: may the signed-in person change this one, and remove them here? */
  changeable?: boolean;
  removable?: boolean;
  /** Only in the list of users: whether „Sperren“ is offered, otherwise the reason. */
  sperrbar?: boolean;
  sperr_grund?: string | null;
};

/** A right with the name the interface shows (single source: the server). */
export type RechtName = { recht: string; beschreibung: string; bereich: string };

/** Rights grouped by area, order as delivered. */
export function nachBereich(liste: RechtName[]): [string, RechtName[]][] {
  const m = new Map<string, RechtName[]>();
  for (const r of liste) m.set(r.bereich, [...(m.get(r.bereich) ?? []), r]);
  return [...m.entries()];
}

export type NewsletterShort = { id: number; name: string; /** Name of the group the operator put it in. */ group?: string | null };

export type Sitzung = {
  all_contacts: boolean;
  benutzer: Benutzer;
  rechte: string[];
  rechte_namen: RechtName[];
  csrf: string;
  superadmin: boolean;
  /** The chosen customer and all those the person has access to. */
  mandant: NewsletterShort;
  mandanten: NewsletterShort[];
  /** Deactivated newsletters of the person, and who to ask about them. */
  paused?: string[];
  operator?: string;
};

export type Antwort<T = Record<string, unknown>> = {
  status: number;
  daten: T;
  fehler: string | null;
  /** The person answered the question before a mail with „Zurück“: nothing happened, no message needed. */
  abgebrochen?: boolean;
};

/** Paths before they became English. An app installed back then starts there and may only navigate below them. */
const FORMER_BASE = '/verwaltung';
const installed = matchMedia('(display-mode: standalone)').matches || (navigator as { standalone?: boolean }).standalone === true;
const former = location.pathname === FORMER_BASE || location.pathname.startsWith(`${FORMER_BASE}/`);
// In a browser a former address moves on to the English one.
if (former && !installed) history.replaceState(null, '', `/admin${location.pathname.slice(FORMER_BASE.length)}${location.search}`);

export const BASIS = former && installed ? FORMER_BASE : '/admin';
/** The API has one address, also for an app installed before. */
export const API = '/admin/api';

// Each tab remembers for itself which customer is chosen and sends it along with every request.
const KUNDE = 'nl-kunde';

// Links in mails name their newsletter (`?newsletter=<id>`): the tab they open remembers none yet. Taken once, so a
// newsletter the person may not see cannot make the page reload forever.
const linked = new URL(location.href);
const linkedNewsletter = linked.searchParams.get('newsletter');
if (linkedNewsletter && /^\d+$/.test(linkedNewsletter)) {
  kundeMerken(Number(linkedNewsletter));
  linked.searchParams.delete('newsletter');
  history.replaceState(null, '', `${linked.pathname}${linked.search}`);
}

class Zustand {
  sitzung = $state<Sitzung | null>(null);
  geladen = $state(false);
  /** The session could not be queried just now (network, server). */
  ausfall = $state<string | null>(null);
  hinweis = $state<string | null>(null);
  /** Feedback that only the next page shows (e.g. „Freigegeben“ after moving to the sends); picked up there. */
  meldung = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string } | null>(null);
  pfad = $state(location.pathname);
  suche = $state(location.search);

  darf(recht: string): boolean {
    if (recht === 'superadmin') return this.sitzung?.superadmin ?? false;
    return this.sitzung?.rechte.includes(recht) ?? false;
  }
}

export const app = new Zustand();

/** Open question „please confirm with the passkey“ (shown by Bestaetigung.svelte). */
class Nachfrage {
  text = $state<string | null>(null);
  #offen: Promise<boolean> | null = null;
  #antworten: ((bestaetigt: boolean) => void) | null = null;

  /** Several requests at once share one question. */
  fragen(text: string): Promise<boolean> {
    this.text = text;
    this.#offen ??= new Promise((r) => (this.#antworten = r));
    return this.#offen;
  }

  beenden(bestaetigt: boolean) {
    this.text = null;
    this.#antworten?.(bestaetigt);
    this.#offen = null;
    this.#antworten = null;
  }
}

export const nachfrage = new Nachfrage();

/** What the server says about a mail before it goes out (428 „mail_bestaetigung“). */
export type MailAngaben = {
  was: string;
  inhalt: string;
  an: string;
  betreff: string;
  absender: string;
  gueltig: string | null;
  hinweis: string | null;
  knopf: string;
};

/** Open question „Jetzt geht eine E-Mail raus“ (shown by MailBestaetigung.svelte), one for all actions. */
class MailRueckfrage {
  angaben = $state<MailAngaben | null>(null);
  #offen: Promise<boolean> | null = null;
  #antworten: ((senden: boolean) => void) | null = null;

  fragen(angaben: MailAngaben): Promise<boolean> {
    this.angaben = angaben;
    this.#offen ??= new Promise((r) => (this.#antworten = r));
    return this.#offen;
  }

  beenden(senden: boolean) {
    this.angaben = null;
    this.#antworten?.(senden);
    this.#offen = null;
    this.#antworten = null;
  }
}

export const mailfrage = new MailRueckfrage();

export function chosenNewsletter(): string | null {
  try {
    return sessionStorage.getItem(KUNDE);
  } catch {
    return null;
  }
}

function kundeMerken(id: number | null) {
  try {
    if (id == null) sessionStorage.removeItem(KUNDE);
    else sessionStorage.setItem(KUNDE, String(id));
  } catch {
    /* without storage the first customer applies */
  }
}

/** Before the tab drops what it holds: what saves by itself is stored first (it needs the session and the newsletter it
 *  was typed in), and each thing that would be lost (the page's own input, a draft left unstored) is asked about. */
async function mayLeave(): Promise<boolean> {
  if (leave.ask && !leave.ask()) return false;
  if (leave.settle && !(await leave.settle()) && !confirmDrop()) return false;
  return mayDropLeftDrafts();
}

/** Choose another customer: reload the page, so nothing of the previous one stays. */
export async function kundeWechseln(id: number): Promise<boolean> {
  // Before the choice is remembered: a person who stays keeps working in this newsletter.
  if (!(await mayLeave())) return false;
  leave.agreed = true; // the reload below must not ask a second time
  kundeMerken(id);
  location.assign(BASIS);
  return true;
}

/** Error text from an answer; technical codes are translated. */
function fehlertext(status: number, daten: Record<string, unknown>): string | null {
  if (status >= 200 && status < 300) return null;
  // The address API answers `error`, the older routes `fehler`.
  const code = daten.error ?? daten.fehler;
  const f = typeof code === 'string' ? code : '';
  if (f === 'recht') return 'Dafür fehlt Ihnen die Berechtigung.';
  if (f === 'csrf') return 'Die Anfrage wurde aus Sicherheitsgründen abgelehnt. Bitte die Seite neu laden.';
  if (f === 'sitzung') return 'Bitte neu anmelden.';
  // The server refuses an oversized upload before reading it, so no message of its own comes with it.
  if (status === 413 && !f) return 'Die Datei ist zu groß. Bitte in kleinere Dateien aufteilen.';
  // On 5xx the general text only if the server sends no understandable one (e.g. mail server not reachable).
  if (f === 'stoerung' || (status >= 500 && !f)) return 'Das hat nicht geklappt. Bitte später noch einmal versuchen.';
  return f || 'Das hat nicht geklappt.';
}

/** How long a page waits for an answer. A read is then asked once more, so a message stands there after twice the time. */
const READ_TIMEOUT_MS = 10_000;
/** Previews only read as well, but they carry the whole mail with them: more time, never repeated. */
const PREVIEW = /(^|\/)(preview|mail-blocks\/render)$/;

const LATER = ' Bitte später noch einmal versuchen.';
const TROUBLE = {
  connection: `Keine Verbindung zum Server.${LATER}`,
  timeout: `Der Server antwortet gerade nicht.${LATER}`,
  unreadable: `Die Antwort des Servers kam nicht vollständig an.${LATER}`,
};
/** `trouble`: no answer came that the page can use; what the server itself says about an error is none. */
type Reply = { status: number; data: Record<string, unknown>; trouble: keyof typeof TROUBLE | null };

/** One request with its answer. `limit` in milliseconds, `left` ends it early (the page was left). */
async function ask(url: string, init: RequestInit, limit?: number, left?: AbortSignal): Promise<Reply> {
  const stop = new AbortController();
  let late = false;
  const timer = limit ? setTimeout(() => ((late = true), stop.abort()), limit) : undefined;
  const leave = () => stop.abort();
  left?.addEventListener('abort', leave);
  let status = 0;
  try {
    const r = await fetch(url, { cache: 'no-store', credentials: 'same-origin', ...init, signal: stop.signal });
    status = r.status;
    const data: unknown = await r.json();
    if (typeof data === 'object' && data !== null) return { status, data: data as Record<string, unknown>, trouble: null };
  } catch {
    if (late) return { status: 0, data: {}, trouble: 'timeout' };
    if (!status) return { status: 0, data: {}, trouble: 'connection' };
  } finally {
    clearTimeout(timer);
    left?.removeEventListener('abort', leave);
  }
  // An error without JSON (a proxy in between) keeps its status and the general sentence.
  return status >= 200 && status < 300 ? { status: 0, data: {}, trouble: 'unreadable' } : { status, data: {}, trouble: status >= 500 ? 'unreadable' : null };
}

/** A save that was still under way when its page was left: what is read next must already see it. */
let leftSaving: Promise<unknown> | null = null;

/** Waits as long as a read waits for its answer, not longer: a save that hangs must not hold up the pages after it. */
export function readAfter(save: Promise<unknown>) {
  const done: Promise<void> = new Promise<void>((resolve) => {
    const timer = setTimeout(resolve, READ_TIMEOUT_MS);
    const settle = () => {
      clearTimeout(timer);
      resolve();
    };
    save.then(settle, settle);
  }).then(() => {
    if (leftSaving === done) leftSaving = null;
  });
  leftSaving = done;
}

/** Requests of the page that is open. Leaving it gives them up: a slow one must not hold up the pages after it. */
let pageReads = new AbortController();

export async function anfrage<T = Record<string, unknown>>(
  methode: 'GET' | 'POST',
  pfad: string,
  inhalt?: unknown,
  bestaetigt = false,
  mailOk = false,
  /** Ask for another customer than the chosen one (account actions on the page per person). */
  forNewsletter?: number,
): Promise<Antwort<T>> {
  const kopf: Record<string, string> = {};
  const kunde = forNewsletter ? String(forNewsletter) : chosenNewsletter();
  if (kunde) kopf['X-Mandant'] = kunde;
  if (methode === 'POST') {
    kopf['Content-Type'] = 'application/json';
    if (app.sitzung) kopf['X-CSRF-Token'] = app.sitzung.csrf;
    if (mailOk) kopf['X-Mail-Bestaetigt'] = 'ja';
  }
  const url = `${API}/${pfad}`;
  const init: RequestInit = { method: methode, headers: kopf, body: methode === 'POST' ? JSON.stringify(inhalt ?? {}) : undefined };
  let reply: Reply;
  if (methode === 'GET') {
    // The session belongs to every page.
    const left = pfad === 'session' ? undefined : pageReads.signal;
    if (left) await leftSaving;
    reply = await ask(url, init, READ_TIMEOUT_MS, left);
    // Once more without a word. Only reads: a change could otherwise happen twice.
    if (reply.trouble && !left?.aborted) reply = await ask(url, init, READ_TIMEOUT_MS, left);
    if (left?.aborted) return { status: 0, daten: {} as T, fehler: null, abgebrochen: true };
  } else {
    reply = await ask(url, init, PREVIEW.test(pfad) ? 2 * READ_TIMEOUT_MS : undefined);
  }
  const { status, data: daten, trouble } = reply;
  const code = daten.error ?? daten.fehler;
  // The remembered customer is not (or no longer) allowed, e.g. after a change of person: reload without it.
  if (status === 403 && code === 'kunde' && kunde && !forNewsletter) {
    kundeMerken(null);
    location.reload();
  }
  if (status === 401 && code === 'sitzung' && app.sitzung) {
    app.sitzung = null;
    app.hinweis = 'Die Sitzung ist abgelaufen. Bitte neu anmelden.';
  }
  // Sensitive change: confirm with the passkey first, then the same request once more.
  if (status === 403 && code === 'bestaetigung' && !bestaetigt) {
    if (await nachfrage.fragen(String(daten.text))) return anfrage<T>(methode, pfad, inhalt, true, mailOk, forNewsletter);
    return { status, daten: daten as T, fehler: 'Nicht gespeichert, weil Sie nicht bestätigt haben.' };
  }
  // Before every mail from the administration: show what goes out first, repeat the request only after „Ja“.
  if (status === 428 && code === 'mail_bestaetigung' && !mailOk) {
    if (await mailfrage.fragen(daten.mail as MailAngaben)) return anfrage<T>(methode, pfad, inhalt, bestaetigt, true, forNewsletter);
    return { status: 0, daten: {} as T, fehler: null, abgebrochen: true };
  }
  if (status === 0 && trouble) {
    const unsure = trouble === 'unreadable' && methode === 'POST' && !PREVIEW.test(pfad);
    return { status, daten: daten as T, fehler: unsure ? 'Die Antwort des Servers kam nicht vollständig an. Bitte die Seite neu laden und prüfen, ob die Änderung gespeichert ist.' : TROUBLE[trouble] };
  }
  return { status, daten: daten as T, fehler: fehlertext(status, daten) };
}

export async function sitzungLaden() {
  let r = await anfrage<Sitzung>('GET', 'session');
  // A session from before the paths became English has a cookie for the former path only: have it handed on.
  if (r.status === 401) {
    await ask(`${FORMER_BASE}/move-session`, {}, READ_TIMEOUT_MS);
    r = await anfrage<Sitzung>('GET', 'session');
  }
  // Short outage: do not act as if the person were signed out; a known session stays.
  const weg = r.status === 0 || r.status >= 500;
  app.ausfall = weg && !app.sitzung ? r.fehler : null;
  if (!weg) {
    app.sitzung = r.status === 200 ? r.daten : null;
    if (app.sitzung?.mandant) kundeMerken(app.sitzung.mandant.id);
  }
  app.geladen = true;
}

/**
 * After sign-in or setup, maybe with a remembered customer in the same tab: the answer to it always names
 * the first customer. If the person belongs to the remembered one, it stays (fetch state and rights for it), else the answer's.
 */
export async function angemeldet(s: Sitzung) {
  app.hinweis = null;
  leftDrafts.keepOnly(s.benutzer.id);
  const gemerkt = chosenNewsletter();
  if (gemerkt !== String(s.mandant?.id) && s.mandanten.some((m) => String(m.id) === gemerkt)) return sitzungLaden();
  kundeMerken(s.mandant?.id ?? null);
  app.sitzung = s;
}

export function hasPermission(permission: string): boolean {
  return app.darf(permission);
}

export async function adminRequest<T>(method: 'GET' | 'POST', path: string, payload?: unknown) {
  const { status, daten: data, fehler: error, abgebrochen: cancelled } = await anfrage<T>(method, path, payload);
  return { status, data, error, cancelled };
}

export async function abmelden() {
  // Ask while still signed in; afterwards the page is gone anyway.
  if (!(await mayLeave())) return;
  leave.ask = null;
  await anfrage('POST', 'sign-out');
  kundeMerken(null);
  app.sitzung = null;
  app.hinweis = 'Sie sind abgemeldet.';
  geheZu('/');
  // The editor, if it was open, hands over while it goes; after that nothing is kept.
  await tick();
  leftDrafts.keepOnly(null);
}

/** Path inside the administration, without `/admin` and without a trailing slash. */
export function teilpfad(): string {
  const p = app.pfad.startsWith(BASIS) ? app.pfad.slice(BASIS.length) : app.pfad;
  return p.replace(/\/+$/, '') || '/';
}

export function href(p: string): string {
  return p === '/' ? BASIS : `${BASIS}${p}`;
}

/** A page with unsaved content sets `ask`; `false` keeps the person on it. Redirects (`ersetzen`) do not ask. */
export const leave: { ask: (() => boolean) | null; settle: (() => Promise<boolean>) | null; agreed: boolean } = { ask: null, settle: null, agreed: false };

/**
 * Shows the page of the current address. It reads the address only when it runs: with page transitions a change can run
 * late, and an older one must not bring its page back over a newer one.
 */
function showAddress() {
  const left = app.pfad;
  const views = viewsOf(teilpfad());
  app.pfad = location.pathname;
  app.suche = location.search;
  // Another view of the same page (settings, „Personen & Rechte“): the page stays and still needs what it is loading.
  if (app.pfad === left || (views && views === viewsOf(teilpfad()))) return;
  pageReads.abort();
  pageReads = new AbortController();
}

export function geheZu(p: string, ersetzen = false) {
  if (!ersetzen && leave.ask && !leave.ask()) return;
  const ziel = p.startsWith(BASIS) ? p : href(p);
  if (ersetzen) history.replaceState(null, '', ziel);
  else history.pushState(null, '', ziel);
  const swap = async () => {
    showAddress();
    window.scrollTo({ top: 0 });
    await tick();
  };
  if (ersetzen) void swap();
  else withSlide(app.pfad, location.pathname, swap);
}

/** Handle clicks on own links without reloading. */
export function verweiseAbfangen(event: MouseEvent) {
  if (event.defaultPrevented || event.button !== 0) return;
  if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
  const a = (event.target as Element).closest('a[href]') as HTMLAnchorElement | null;
  if (!a || a.target || a.hasAttribute('download')) return;
  const u = new URL(a.href, location.href);
  if (u.origin !== location.origin || !u.pathname.startsWith(BASIS) || u.pathname.startsWith(`${API}/`)) return;
  event.preventDefault();
  geheZu(u.pathname + u.search + u.hash);
}

window.addEventListener('popstate', (event) => {
  // Back and forward have already changed the address: a person who stays gets the page's own address again.
  if (location.pathname !== app.pfad && leave.ask && !leave.ask()) return history.pushState(null, '', app.pfad + app.suche);
  const swap = async () => {
    showAddress();
    await tick();
  };
  // A swipe back in the browser already animates itself.
  if ((event as PopStateEvent & { hasUAVisualTransition?: boolean }).hasUAVisualTransition) void swap();
  else withSlide(app.pfad, location.pathname, swap);
});

// Appearance: system, light or dark, stored in this browser only.
export type Darstellung = 'system' | 'hell' | 'dunkel';
const SCHLUESSEL = 'nl-darstellung';

class Thema {
  wahl = $state<Darstellung>(lesen());

  setzen(w: Darstellung) {
    this.wahl = w;
    try {
      localStorage.setItem(SCHLUESSEL, w);
    } catch {
      /* without storage only for this page */
    }
    anwenden(w);
  }
}

function lesen(): Darstellung {
  try {
    const w = localStorage.getItem(SCHLUESSEL);
    if (w === 'hell' || w === 'dunkel') return w;
  } catch {
    /* no storage */
  }
  return 'system';
}

const dunkelMedia = window.matchMedia('(prefers-color-scheme: dark)');
function anwenden(w: Darstellung) {
  const dunkel = w === 'dunkel' || (w === 'system' && dunkelMedia.matches);
  document.documentElement.classList.toggle('dark', dunkel);
}
dunkelMedia.addEventListener('change', () => anwenden(thema.wahl));

export const thema = new Thema();
anwenden(thema.wahl);

// Display of times (the server delivers UTC without a zone). German time wherever the computer is,
// as the assistant says it.
export const timeZone = 'Europe/Berlin';
const datumZeit = new Intl.DateTimeFormat('de-DE', { dateStyle: 'medium', timeStyle: 'short', timeZone });
const nurDatum = new Intl.DateTimeFormat('de-DE', { dateStyle: 'medium', timeZone });
const isoDay = new Intl.DateTimeFormat('en-CA', { timeZone });

/** The German calendar day `back` days before the one of `d`, as YYYY-MM-DD. */
export function germanDay(d: Date = new Date(), back = 0): string {
  const day = new Date(`${isoDay.format(d)}T12:00:00Z`);
  day.setUTCDate(day.getUTCDate() - back);
  return day.toISOString().slice(0, 10);
}

function alsDatum(s: string): Date {
  // A bare day ("2026-11-28") is read as such; with a "Z" behind it WebKit cannot read it.
  return new Date(/^\d{4}-\d\d-\d\d$|[zZ]|[+-]\d\d:?\d\d$/.test(s) ? s : `${s}Z`);
}

export function zeit(s: string | null | undefined): string {
  return s ? datumZeit.format(alsDatum(s)) : '–';
}

const weekday = new Intl.DateTimeFormat('de-DE', { weekday: 'long', day: '2-digit', month: '2-digit', year: 'numeric', timeZone });

/** „am Montag, 28.12.2026 um 08:00 Uhr“ */
export function germanMoment(s: string): string {
  const d = alsDatum(s);
  return `am ${weekday.format(d)} um ${uhrzeit(d)} Uhr`;
}

const shortDay = new Intl.DateTimeFormat('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit', timeZone });

/** „Mo., 28.12., 08:00“ for a badge. */
export function shortMoment(s: string): string {
  const d = alsDatum(s);
  return `${shortDay.format(d)}, ${uhrzeit(d)}`;
}

export function datum(s: string | null | undefined): string {
  return s ? nurDatum.format(alsDatum(s)) : '–';
}

export function uhrzeit(d: Date): string {
  return d.toLocaleTimeString('de-DE', { hour: '2-digit', minute: '2-digit', timeZone });
}

const MONATE = ['Januar', 'Februar', 'März', 'April', 'Mai', 'Juni', 'Juli', 'August', 'September', 'Oktober', 'November', 'Dezember'];

/** Version of the consent text, readable: „2026-12“ → „Stand Dezember 2026“. */
export function fassung(f: string | null | undefined): string {
  if (!f?.trim()) return '–';
  if (f.trim() === 'mailchimp-import') return 'aus Mailchimp übernommen';
  if (f.trim().startsWith('weg-')) return 'Text des Formulars';
  const m = f.trim().match(/^(\d{4})-(\d{2})$/);
  return m && +m[2] >= 1 && +m[2] <= 12 ? `Stand ${MONATE[+m[2] - 1]} ${m[1]}` : `Stand ${f.trim()}`;
}

/** Empty text as a dash. */
export function oderStrich(t: string | null | undefined): string {
  return t?.trim() ? t : '–';
}

export function zahl(n: number | null | undefined): string {
  return n == null ? '–' : n.toLocaleString('de-DE');
}

export function prozent(q: number | null | undefined): string {
  return q == null ? '–' : `${(q * 100).toLocaleString('de-DE', { maximumFractionDigits: 1 })} %`;
}

const dayMonth = new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'long', timeZone });

/** „14. Januar“ */
export function dayAndMonth(s: string): string {
  return dayMonth.format(alsDatum(s));
}
