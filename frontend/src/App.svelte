<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api } from '$lib/api';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Checkbox } from '$lib/components/ui/checkbox';
  import { Label } from '$lib/components/ui/label';
  import { Card } from '$lib/components/ui/card';

  type Ansicht =
    | 'laden'
    | 'anmelden'
    | 'danke'
    | 'angemeldet'
    | 'bestaetigen'
    | 'bestaetigt'
    | 'schon-bestaetigt'
    | 'abmelden'
    | 'abgemeldet'
    | 'abmeldelink'
    | 'abmeldelink-danke'
    | 'vormerkung-bestaetigen'
    | 'vormerkung-bestaetigt'
    | 'vormerkung-austragen'
    | 'vormerkung-ausgetragen'
    | 'vormerkung-ungueltig'
    | 'link-ungueltig'
    | 'geschlossen'
    | 'zuviele'
    | 'stoerung'
    | 'unbekannt';

  // The signup page is edited under "Mails an Leser" (card E2A85267); /api/settings brings its words.
  type Signup = {
    title: string;
    above: string;
    below: string;
    email_label: string;
    email_placeholder: string;
    button: string;
    consent: string;
    consent_hint: string;
    choice_more?: string;
    whole?: Whole;
  };
  // A page changed with all its lines: logo and footer are part of it, the frame here adds none of its own.
  type Whole = {
    top: { logo: Logo | null; align: 'left' | 'center' | 'right' | null; link: string } | null;
    others?: { title: string; button: string; done: string };
    after: string;
  };
  let signup = $state<Signup | null>(null);
  let topic = $state('');

  const titel: Record<Exclude<Ansicht, 'anmelden'>, string> = {
    laden: 'Newsletter',
    danke: 'Bitte prüfen Sie Ihr Postfach',
    angemeldet: 'Vielen Dank!',
    bestaetigen: 'Anmeldung bestätigen',
    bestaetigt: 'Sie sind angemeldet',
    'schon-bestaetigt': 'Sie sind schon angemeldet',
    abmelden: 'Vom Newsletter abmelden',
    abgemeldet: 'Sie sind abgemeldet',
    abmeldelink: 'Vom Newsletter abmelden',
    'abmeldelink-danke': 'Bitte prüfen Sie Ihr Postfach',
    'link-ungueltig': 'Dieser Link ist nicht mehr gültig',
    geschlossen: 'Zurzeit keine Anmeldung',
    'vormerkung-bestaetigen': 'Eintrag bestätigen',
    'vormerkung-bestaetigt': 'Ihr Eintrag ist bestätigt.',
    'vormerkung-austragen': 'Nur diese Mails beenden',
    'vormerkung-ausgetragen': 'Diese Mails sind beendet',
    'vormerkung-ungueltig': 'Dieser Link ist nicht mehr gültig.',
    zuviele: 'Einen Moment bitte',
    stoerung: 'Das hat leider nicht geklappt',
    unbekannt: 'Seite nicht gefunden',
  };

  const params = new URLSearchParams(window.location.search);
  const token = params.get('token') ?? '';
  // Public pages of further customers live under /c/<id>/…; the first customer has them at the root.
  // On a customer's own address (news.…) there is no /c/…; the server then names the customer in the page head.
  const ausPfad = window.location.pathname.match(/^\/c\/([a-z0-9-]+)(?=\/|$)/)?.[1] ?? '';
  const kunde =
    ausPfad ||
    (document.querySelector('meta[name="newsletter-customer"]')?.getAttribute('content') ?? '');
  const basis = ausPfad ? `/c/${ausPfad}` : '';
  const pfad = window.location.pathname.slice(basis.length).replace(/\/+$/, '') || '/';
  // /subscribe/<key>: the page of one newsletter, which is preselected.
  const seite = pfad.match(/^\/subscribe\/([a-z0-9-]+)$/)?.[1] ?? '';

  type Newsletter = { kennung: string; name: string; beschreibung: string };
  // Public newsletters; with more than one, the form becomes a selection.
  let liste = $state<Newsletter[]>([]);
  // The words around the list of several newsletters; what the person agrees to goes back with the signup.
  let several = $state({ legend: '', note: '' });
  const severalWording = () =>
    [
      several.legend,
      ...liste.filter((n) => gewaehlt.includes(n.kennung)).map((n) => (n.beschreibung ? `${n.name}: ${n.beschreibung}` : n.name)),
      several.note,
    ].join('\n');
  let gewaehlt = $state<string[]>(seite ? [seite] : []);
  let weitereZeigen = $state(!seite);
  // Name of the newsletter that confirmation and unsubscribing are about (empty if there is only one).
  let newsletter = $state('');
  // After unsubscribing: what the person still receives, and whether they just unsubscribed from everything.
  let weitere = $state<string[]>([]);
  let alleAbgemeldet = $state(false);

  const mehrere = $derived(liste.length > 1);
  const angezeigt = $derived(
    [...liste]
      .sort((a, b) => Number(b.kennung === seite) - Number(a.kennung === seite))
      .filter((n) => weitereZeigen || n.kennung === seite),
  );

  function waehle(kennung: string, an: boolean) {
    gewaehlt = an ? [...gewaehlt, kennung] : gewaehlt.filter((k) => k !== kennung);
  }

  let ansicht = $state<Ansicht>('laden');
  let absender = $state('');
  // Links to privacy policy and imprint, only those entered for the customer.
  // Switched off for this newsletter: no page offers the way there.
  let signupOff = $state(false);
  let rechtliches = $state<{ name: string; adresse: string }[]>([]);
  type Logo = { src: string; dark_src?: string; alt: string; width: number; height: number };
  type Contact = Partial<Record<'name' | 'street' | 'city' | 'phone' | 'email' | 'website', string>>;
  let logo = $state<Logo | null>(null);
  let contact = $state<Contact>({});
  const dial = (phone: string) => `tel:${(phone.trim().startsWith('+') ? phone.replace('(0)', '') : phone).replace(/[^\d+]/g, '')}`;
  let art = $state<'bestaetigen' | 'abmelden'>('bestaetigen');
  // Links from the pre-registration mail (`/preregistration/…`): which step and for which tag.
  const vormerkung = pfad === '/preregistration/confirm' ? 'bestaetigen' : pfad === '/preregistration/unsubscribe' ? 'abmelden' : null;
  const vormerkungApi = `/api/preregistration/${vormerkung === 'bestaetigen' ? 'confirm' : 'unsubscribe'}`;
  let tag = $state('');
  // Whether the link of a tag mail could end the newsletter, too.
  let tagSubscribed = $state(false);
  let email = $state('');
  let einwilligung = $state(false);
  let website = $state('');
  // Signup protection: the page loads the widget only if the customer switched it on for this way.
  type Schutz = { sitekey: string; action: string; script: string; api: string; status_line: boolean };
  let schutz = $state<Schutz | null>(null);
  let schutzFeld = $state<HTMLElement | null>(null);
  let schutzToken = '';
  let schutzWartet: (() => void) | null = null;
  // Set when the check's script did not load: the next attempt to send loads it again.
  let loadCheckAgain: (() => void) | null = null;
  type Widget = { render: (el: HTMLElement, o: Record<string, unknown>) => string; remove: (el: HTMLElement) => void; reset: (el: HTMLElement) => void };
  const widget = () => (window as unknown as { turnstile?: Widget }).turnstile;
  let errorText = $state('');
  // What the security check says when it does not work (it shows nothing while all is well).
  let checkError = $state('');
  let checkDone = $state('');
  // What the check says while all is well, for the line under the button.
  let checkStatus = $state('');
  const shownError = $derived(errorText || checkError);
  let errorField = $state('');
  let sendet = $state(false);
  let ueberschrift = $state<HTMLElement | null>(null);
  // Where the throttling came from: signup or the request for a new unsubscribe link.
  let zuvieleBei = $state<'anmelden' | 'abmeldelink'>('anmelden');
  let retryHour = $state(false);
  // Confirmation pages (card 336C5489): heading and HTML come from the server, as set under "Mails an Leser".
  // The words of the buttons, fields and sentences of one state of the pages; see `Block::Controls`.
  type Controls = { waiting?: string; prompt?: string; email_label?: string; button?: string; alternative?: string; second_button?: string };
  type Page = { title: string; html: string; whole?: Whole | null; controls?: Controls; after?: string; newsletter?: string };
  // Pages somebody published for a state (card 7B2A7130), by kind; every other state has the words written here.
  let texts = $state<Record<string, Page>>({});
  // Own words of the newsletter for what the form says by itself.
  let messages = $state<Record<string, string>>({});
  let page = $state<Page | null>(null);
  function takePage(daten: Record<string, unknown>) {
    const p = daten.page as Page | undefined;
    page = p && typeof p.title === 'string' && typeof p.html === 'string' ? p : null;
  }
  const pageViews: Ansicht[] = ['danke', 'bestaetigt', 'abgemeldet'];
  const showsPage = $derived(!!page && (pageViews.includes(ansicht) || (ansicht === 'link-ungueltig' && art === 'bestaetigen')));

  const stateKind = $derived.by(() => {
    switch (ansicht) {
      case 'angemeldet': return 'page_signed_up';
      case 'bestaetigen': return 'page_confirm';
      case 'schon-bestaetigt': return 'page_already';
      case 'abmelden': return 'page_unsub';
      case 'abmeldelink': return 'page_unsub_request';
      case 'abmeldelink-danke': return 'page_unsub_sent';
      case 'link-ungueltig': return art === 'abmelden' ? 'page_unsub_invalid' : '';
      case 'geschlossen': return 'page_closed';
      case 'zuviele': return zuvieleBei === 'abmeldelink' ? 'page_busy_unsub' : 'page_busy';
      case 'stoerung': return 'page_error';
      case 'unbekannt': return 'page_not_found';
      case 'vormerkung-bestaetigen': return 'page_tag_confirm';
      case 'vormerkung-bestaetigt': return 'page_tag_confirmed';
      case 'vormerkung-austragen': return 'page_tag_leave';
      case 'vormerkung-ausgetragen': return 'page_tag_left';
      case 'vormerkung-ungueltig': return 'page_tag_invalid';
      default: return '';
    }
  });
  const own = $derived<Page | null>(texts[stateKind] ?? null);
  const escapeHtml = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
  // The server leaves the two names only this page knows.
  const named = (s = '', escape = false) => {
    const name = newsletter || own?.newsletter || '';
    return s.replaceAll('{{newsletter}}', () => (escape ? escapeHtml(name) : name)).replaceAll('{{tag}}', () => (escape ? escapeHtml(tag) : tag));
  };

  const whole = $derived<Whole | null>((own ? own.whole : ansicht === 'anmelden' ? signup?.whole : showsPage ? page!.whole : null) ?? null);
  const topLogo = $derived(whole ? (whole.top?.logo ?? null) : logo);
  const topAlign = $derived(whole?.top?.align ?? 'left');

  const kopf = $derived(own ? named(own.title) : ansicht === 'anmelden' ? (signup?.title ?? titel.laden) : showsPage ? page!.title : titel[ansicht]);
  // A sender that only says "Newsletter" (the preset) or repeats the heading is not written a second time.
  const sameAsHeading = $derived(['', 'newsletter', kopf.trim().toLowerCase()].includes(absender.trim().toLowerCase()));

  $effect(() => {
    document.title = sameAsHeading ? kopf : `${kopf} – ${absender}`;
  });

  async function zeige(a: Ansicht) {
    const wechsel = ansicht !== 'laden' && a !== ansicht;
    ansicht = a;
    // After a change, move to the new heading (for screen readers and keyboard).
    if (wechsel) {
      await tick();
      ueberschrift?.focus();
    }
  }

  function linkFehler(status: number, a: 'bestaetigen' | 'abmelden', daten: Record<string, unknown> = {}) {
    takePage(daten);
    if (status === 404 || status === 410) {
      art = a;
      zeige('link-ungueltig');
    } else {
      zeige('stoerung');
    }
  }

  function vormerkFehler(status: number) {
    zeige(status === 404 || status === 410 ? 'vormerkung-ungueltig' : 'stoerung');
  }

  onMount(async () => {
    // Preview from "Mails an Leser": the page with its frame, without asking the server.
    const preview = document.querySelector('meta[name="newsletter-page-preview"]')?.getAttribute('content');
    if (preview) {
      const p = JSON.parse(preview) as { view: Ansicht; kind?: string; title: string; html: string; whole?: Whole | null; controls?: Controls; after?: string; sender: string; legal: { name: string; adresse: string }[]; contact?: Contact; logo?: Logo | null; signup?: Signup | null };
      contact = p.contact ?? {};
      logo = p.logo ?? null;
      absender = p.sender;
      rechtliches = p.legal;
      page = { title: p.title, html: p.html, whole: p.whole };
      signup = p.signup ?? null;
      if (p.kind) texts = { [p.kind]: { title: p.title, html: p.html, whole: p.whole, controls: p.controls, after: p.after } };
      // Which state the preview shows where one view of this app stands for two.
      if (p.kind === 'page_unsub_invalid') art = 'abmelden';
      // The page to end tag mails with both buttons, as a subscriber of the newsletter sees it.
      tagSubscribed = p.kind === 'page_tag_leave';
      if (p.kind === 'page_busy_unsub') zuvieleBei = 'abmeldelink';
      manual = true;
      zeige(p.view);
      return;
    }
    const q = new URLSearchParams();
    if (kunde) q.set('kunde', kunde);
    if (seite) q.set('newsletter', seite);
    const einst = api('GET', `/api/settings${q.size ? `?${q}` : ''}`).then((r) => {
      signupOff = r.daten.signup_page === false;
      if (typeof r.daten.absender === 'string') absender = r.daten.absender;
      signup = (r.daten.signup as Signup | undefined) ?? null;
      texts = (r.daten.texts as Record<string, Page> | undefined) ?? {};
      messages = (r.daten.messages as Record<string, string> | undefined) ?? {};
      if (typeof r.daten.thema === 'string') topic = r.daten.thema;
      if (Array.isArray(r.daten.liste)) liste = r.daten.liste as Newsletter[];
      if (r.daten.several) several = r.daten.several as typeof several;
      contact = (r.daten.contact as Contact | undefined) ?? {};
      logo = (r.daten.logo as Logo | undefined) ?? null;
      const p = r.daten.protection as Schutz | undefined;
      if (p && typeof p.sitekey === 'string') schutz = p;
      rechtliches = [
        { name: 'Impressum', adresse: r.daten.impressum_url },
        { name: 'Datenschutz', adresse: r.daten.datenschutz_url },
      ].filter((l): l is { name: string; adresse: string } => typeof l.adresse === 'string' && l.adresse !== '');
      return r;
    });
    if (vormerkung) {
      const [r] = await Promise.all([api('GET', `${vormerkungApi}?token=${encodeURIComponent(token)}`), einst]);
      if (typeof r.daten.tag === 'string') tag = r.daten.tag;
      tagSubscribed = r.daten.subscribed === true;
      if (r.status === 200 && r.daten.already === true) zeige('schon-bestaetigt');
      else if (r.status === 200) {
        if (vormerkung === 'bestaetigen') takeCheck(r.daten);
        zeige(vormerkung === 'bestaetigen' ? 'vormerkung-bestaetigen' : 'vormerkung-austragen');
      }
      else vormerkFehler(r.status);
    } else if (pfad === '/subscribe' || seite) {
      const r = await einst;
      // A switched-off signup page is an unknown page like any other.
      if (signupOff || (seite && r.status === 404)) zeige('unbekannt');
      else if (r.daten.paused === true || (Array.isArray(r.daten.liste) && !liste.length)) zeige('geschlossen');
      else zeige(signup ? 'anmelden' : 'stoerung');
    } else if (pfad === '/unsubscribe' && !token) {
      await einst;
      zeige('abmeldelink');
    } else if (pfad === '/confirm' || pfad === '/unsubscribe') {
      const a = pfad === '/confirm' ? 'bestaetigen' : 'abmelden';
      const kundeParam = kunde ? `&kunde=${encodeURIComponent(kunde)}` : '';
      const [r] = await Promise.all([api('GET', `/api/${a === 'bestaetigen' ? 'confirm' : 'unsubscribe'}?token=${encodeURIComponent(token)}${kundeParam}`), einst]);
      if (typeof r.daten.newsletter === 'string') newsletter = r.daten.newsletter;
      if (r.status === 200 && r.daten.already === true) zeige('schon-bestaetigt');
      else if (r.status === 200) {
        if (a === 'bestaetigen') takeCheck(r.daten);
        zeige(a);
      } else linkFehler(r.status, a, r.daten);
    } else {
      await einst;
      zeige('unbekannt');
    }
  });

  // Loads the widget once the form is shown; it starts on the first input and fills in its answer by itself.
  $effect(() => {
    const el = schutzFeld;
    const s = schutz;
    if (!el || !s) return;
    // Errors of the check (not working, try again) go to the line under the button; its own line stays unseen.
    const failedStates = ['retry', 'unavailable'];
    const observer = new MutationObserver(() => {
      const note = el.querySelector<HTMLElement>('.torwache-status');
      if (!note) return;
      const failed = failedStates.includes(note.dataset.state ?? '');
      // Screen readers hear only that the check is done: the widget's own region is silenced (it also says "not sent
      // yet" and "please send again", though the form sends by itself), the region below announces the success.
      if (note.getAttribute('aria-live') !== 'off') note.setAttribute('aria-live', 'off');
      checkDone = note.dataset.state === 'done' ? (note.textContent ?? '') : '';
      checkError = failed ? (note.textContent ?? '') : '';
      checkStatus = ['running', 'done'].includes(note.dataset.state ?? '') ? (note.textContent ?? '') : '';
    });
    observer.observe(el, { subtree: true, childList: true, characterData: true, attributes: true });
    const start = () =>
      widget()?.render(el, {
        sitekey: s.sitekey,
        action: s.action,
        status: 'screen-reader',
        callback: (t: string) => {
          schutzToken = t;
          schutzWartet?.();
        },
        'expired-callback': () => (schutzToken = ''),
      });
    if (widget()) start();
    else {
      const load = () => {
        const tag = document.createElement('script');
        tag.src = `${s.script}?render=explicit`;
        tag.dataset.apiBase = s.api;
        tag.onload = start;
        tag.onerror = () => {
          tag.remove();
          loadCheckAgain = load;
          schutzWartet?.();
        };
        document.head.append(tag);
      };
      load();
    }
    return () => observer.disconnect();
  });

  /** Waits until the widget has its answer (it is usually ready before the person submits). */
  function schutzBereit(): Promise<void> {
    if (!schutz || schutzToken || loadCheckAgain) return Promise.resolve();
    return new Promise((fertig) => {
      const ende = setTimeout(fertig, 60000);
      schutzWartet = () => {
        clearTimeout(ende);
        schutzWartet = null;
        fertig();
      };
    });
  }

  // The page checks its fields itself, so the browser shows no bubble of its own: one message, under the button,
  // and the focus on the field it is about (as in the embed code, src/ways.rs).
  async function complete(withConsent: boolean): Promise<boolean> {
    errorText = '';
    errorField = '';
    const field = document.getElementById('email') as HTMLInputElement;
    if (!field.checkValidity()) {
      errorText = field.value
        ? (messages.email_check ?? 'Bitte prüfen Sie Ihre E-Mail-Adresse.')
        : (messages.email_missing ?? 'Bitte geben Sie Ihre E-Mail-Adresse ein.');
      errorField = 'email';
    } else if (withConsent && !einwilligung) {
      errorText = messages.checkbox_missing ?? 'Bitte setzen Sie das Häkchen.';
      errorField = 'einwilligung';
    } else return true;
    await tick();
    document.getElementById(errorField)?.focus();
    return false;
  }

  /** The message goes once its field is put right. */
  function corrected(field: string, right: boolean) {
    if (errorField !== field || !right) return;
    errorText = '';
    errorField = '';
  }

  async function anmelden(e: SubmitEvent) {
    e.preventDefault();
    if (sendet) return;
    errorText = '';
    errorField = '';
    // With several newsletters and none chosen, the server says so.
    if (!(mehrere && !gewaehlt.length) && !(await complete(!mehrere))) return;
    sendet = true;
    // A check that did not load is loaded again, then waited for like the first time.
    const again = loadCheckAgain;
    loadCheckAgain = null;
    again?.();
    await schutzBereit();
    if (loadCheckAgain) {
      sendet = false;
      await showError({ fehler: messages.not_sent ?? 'Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.', feld: '' });
      return;
    }
    const antwort = schutzToken;
    // Each answer counts once: after this attempt the widget computes a new one.
    schutzToken = '';
    if (schutz && schutzFeld) widget()?.reset(schutzFeld);
    const r = await api('POST', '/api/subscribe', {
      protection: antwort,
      email: email.trim(),
      // In the selection the ticks themselves are the consent.
      einwilligung: mehrere ? gewaehlt.length > 0 : einwilligung,
      website,
      quelle: params.get('quelle') ?? '',
      kunde,
      newsletters: mehrere ? gewaehlt : seite ? [seite] : undefined,
      // The sentence next to the box, as the person saw it: it is the record of the consent.
      consent_wording: mehrere ? severalWording() : signup ? `${signup.consent} ${signup.consent_hint}` : undefined,
    });
    sendet = false;
    if (r.status === 200) takePage(r.daten);
    if (r.status === 200) zeige(r.daten.sofort === true ? 'angemeldet' : 'danke');
    else if (r.status === 422 || r.status === 400) await showError(r.daten);
    else if (r.status === 429) {
      retryHour = r.daten.retry === 'hour';
      zuvieleBei = 'anmelden';
      zeige('zuviele');
    } else zeige('stoerung');
  }

  async function showError(daten: Record<string, unknown>) {
    errorText = String(daten.fehler ?? messages.not_sent ?? 'Bitte versuchen Sie es noch einmal.');
    errorField = String(daten.feld ?? 'email');
    await tick();
    // A wrong address is corrected right there; the field is marked and described by the message.
    document.getElementById(errorField === 'email' ? 'email' : 'error')?.focus();
  }

  async function linkAnfordern(e: SubmitEvent) {
    e.preventDefault();
    if (sendet || !(await complete(false))) return;
    sendet = true;
    const r = await api('POST', '/api/unsubscribe-link', { email: email.trim(), website, kunde });
    sendet = false;
    if (r.status === 200) zeige('abmeldelink-danke');
    else if (r.status === 422 || r.status === 400) await showError(r.daten);
    else if (r.status === 429) {
      retryHour = r.daten.retry === 'hour';
      zuvieleBei = 'abmeldelink';
      zeige('zuviele');
    }
    else zeige('stoerung');
  }

  // The link in the mail confirms by itself (card 8C22F95F): the page runs the bot protection unseen and sends the
  // confirmation once it passed. Opening the page alone changes nothing, and whoever the check does not let through,
  // or who cannot reach it, gets the button.
  type Check = { sitekey: string; action: string; script: string; api: string };
  let check = $state<Check | null>(null);
  let checkBox = $state<HTMLElement | null>(null);
  let manual = $state(false);
  function takeCheck(daten: Record<string, unknown>) {
    const c = daten.check as Check | undefined;
    if (c && typeof c.sitekey === 'string') check = c;
    else manual = true;
  }
  // Not a delay after the mail: only how long a page waits for a check that neither passes nor fails.
  const CHECK_PATIENCE_MS = 10_000;
  $effect(() => {
    const el = checkBox;
    const c = check;
    if (!el || !c) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let over = false;
    const fallBack = () => {
      over = true;
      clearTimeout(timer);
      observer.disconnect();
      widget()?.remove(el);
      manual = true;
    };
    const observer = new MutationObserver(() => {
      const state = el.querySelector<HTMLElement>('.torwache-status')?.dataset.state;
      if (state === 'retry' || state === 'unavailable') fallBack();
    });
    observer.observe(el, { subtree: true, childList: true, attributes: true });
    // The clock starts when somebody can see the page (the check waits for that too), and before its script is
    // loaded: a script that never arrives must not leave the page without the button.
    const arm = () => {
      if (document.visibilityState === 'visible') timer = setTimeout(fallBack, CHECK_PATIENCE_MS);
      else document.addEventListener('visibilitychange', arm, { once: true });
    };
    arm();
    const start = () => {
      if (over) return;
      widget()?.render(el, {
        sitekey: c.sitekey,
        action: c.action,
        status: 'screen-reader',
        callback: (t: string) => {
          clearTimeout(timer);
          observer.disconnect();
          if (ansicht === 'vormerkung-bestaetigen') vormerkenWith(t);
          else confirm(t);
        },
      });
    };
    if (widget()) start();
    else {
      const tag = document.createElement('script');
      tag.src = `${c.script}?render=explicit`;
      tag.dataset.apiBase = c.api;
      tag.onload = start;
      tag.onerror = fallBack;
      document.head.append(tag);
    }
    return () => {
      over = true;
      document.removeEventListener('visibilitychange', arm);
      clearTimeout(timer);
      observer.disconnect();
    };
  });

  /** `answer` of the bot protection; empty when the button was pressed. */
  async function confirm(answer: string) {
    if (sendet || ansicht !== 'bestaetigen') return;
    sendet = true;
    const r = await api('POST', '/api/confirm', { token, kunde, protection: answer });
    sendet = false;
    if (r.status === 422 && answer) manual = true;
    else if (r.status !== 200) linkFehler(r.status, 'bestaetigen', r.daten);
    else if (r.daten.ergebnis === 'schon-bestaetigt') zeige('schon-bestaetigt');
    else {
      takePage(r.daten);
      zeige('bestaetigt');
    }
  }

  function bestaetigen(e: SubmitEvent) {
    e.preventDefault();
    confirm('');
  }

  async function abmelden(e: SubmitEvent, alle = false) {
    e.preventDefault();
    if (sendet) return;
    sendet = true;
    const r = await api('POST', '/api/unsubscribe', { token, alle });
    sendet = false;
    if (r.status !== 200) return linkFehler(r.status, 'abmelden');
    takePage(r.daten);
    weitere = Array.isArray(r.daten.weitere) ? (r.daten.weitere as string[]) : [];
    alleAbgemeldet = alle;
    await zeige('abgemeldet');
    // The button „Auch von allen anderen …“ disappears; the focus moves to the heading.
    if (alle) ueberschrift?.focus();
  }

  function vormerken(e: SubmitEvent) {
    e.preventDefault();
    vormerkenWith('');
  }

  async function vormerkenWith(answer: string) {
    if (sendet || !vormerkung) return;
    sendet = true;
    const r = await api('POST', vormerkungApi, { token, protection: answer });
    sendet = false;
    if (r.status === 422 && answer) {
      manual = true;
      return;
    }
    if (r.status === 200 && r.daten.ergebnis === 'schon-bestaetigt') return zeige('schon-bestaetigt');
    if (r.status === 200) zeige(vormerkung === 'bestaetigen' ? 'vormerkung-bestaetigt' : 'vormerkung-ausgetragen');
    else vormerkFehler(r.status);
  }

  const knopf =
    'h-auto min-h-[54px] w-full rounded-md px-6 py-3 text-[1.0625rem] font-semibold leading-snug whitespace-normal hover:bg-primary-hover sm:w-auto sm:min-w-56';
  const absatz = 'mb-5';
  const leise = 'mb-5 text-[0.975rem] text-muted-foreground';
  const haken =
    'mt-0.5 size-6 rounded-[5px] border-[1.5px] border-input bg-card dark:bg-card data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground dark:data-[state=checked]:bg-primary aria-invalid:border-destructive [&_[data-slot=checkbox-indicator]>svg]:size-5';
  const link = 'text-primary underline decoration-1 underline-offset-[0.18em] hover:text-primary-hover';
  // Splits text so that words like „E-Mail“ are output as a whole (without a break at the hyphen).
  function ohneTrennung(text: string): { text: string; fest: boolean }[] {
    return text.split(/(E-Mail(?:-[\p{L}]+)?)/u).map((t, i) => ({ text: t, fest: i % 2 === 1 }));
  }
  const newsletterVon = $derived(absender && absender.toLowerCase() !== 'newsletter' ? `den Newsletter von ${absender}` : 'unseren Newsletter');
</script>

<!-- Outputs text in which „E-Mail“ (also „E-Mail-Adresse“) never wraps at the hyphen. -->
{#snippet ungetrennt(text: string)}
  {#each ohneTrennung(text) as teil, i (i)}{#if teil.fest}<span class="whitespace-nowrap">{teil.text}</span
      >{:else}{teil.text}{/if}{/each}
{/snippet}

<!-- A confirmation page from "Mails an Leser": built by the server from blocks, text escaped there. -->
{#snippet pageContent()}
  {#if page}<div class="reader-page" data-testid="page-content">{@html page.html}</div>{/if}
{/snippet}

<!-- The one place for every message of the form (field, server, check), under the button. Its room is always there, so the form keeps its height. -->
{#snippet errorLine()}
  <!-- Room for a message, so nothing jumps; with own blocks under the signup form that room would be a hole. -->
  <div id="error" role="alert" tabindex="-1" class={['mt-4 outline-none', !(ansicht === 'anmelden' && signup?.below) && 'min-h-40 min-[400px]:min-h-36 sm:min-h-20']} data-testid="error-line">
    {#if shownError}
      <p class="m-0 rounded-md border-l-4 border-destructive bg-destructive-bg px-4 py-3 text-base font-semibold text-pretty text-destructive">
        {@render ungetrennt(shownError)}
      </p>
    {:else if schutz?.status_line && checkStatus}
      <p class="m-0 text-base text-muted-foreground" aria-hidden="true" data-testid="status-line">{checkStatus}</p>
    {/if}
  </div>
{/snippet}

{#snippet emailFeld(own_label?: string)}
  <div>
    <Label for="email" class="mb-2 block text-[1.0625rem] leading-normal font-semibold">{@render ungetrennt(own_label ?? (ansicht === 'anmelden' && signup ? signup.email_label : 'Ihre E-Mail-Adresse'))}</Label>
    <Input
      type="email"
      id="email"
      name="email"
      placeholder={ansicht === 'anmelden' ? signup?.email_placeholder || undefined : undefined}
      bind:value={email}
      oninput={(e) => corrected('email', e.currentTarget.checkValidity())}
      required
      maxlength={254}
      autocomplete="email"
      spellcheck={false}
      aria-invalid={errorField === 'email' ? 'true' : undefined}
      aria-describedby={errorField === 'email' ? 'error' : undefined}
      class="h-[52px] rounded-md border-[1.5px] border-input bg-card px-3.5 text-[1.0625rem] md:text-[1.0625rem] dark:bg-card aria-invalid:border-2 aria-invalid:border-destructive dark:aria-invalid:border-destructive"
    />
  </div>
{/snippet}

{#snippet linkFormular(neu: boolean)}
  <p class={absatz}>
    Geben Sie Ihre <span class="whitespace-nowrap">E-Mail-Adresse</span> ein, dann schicken wir Ihnen einen {neu ? 'neuen ' : ''}Abmelde-Link.
  </p>
  {@render linkFields('Ihre E-Mail-Adresse', 'Abmelde-Link senden')}
{/snippet}

{#snippet linkFields(label: string, button: string)}
  <form method="post" novalidate class="mt-7" onsubmit={linkAnfordern}>
    {@render emailFeld(label)}
    <div class="versteckt" aria-hidden="true">
      <label for="website">Dieses Feld bitte leer lassen</label>
      <input type="text" id="website" name="website" bind:value={website} tabindex="-1" autocomplete="off" />
    </div>
    <Button type="submit" class={`${knopf} mt-7`} disabled={sendet}>{button}</Button>
    {@render errorLine()}
  </form>
{/snippet}

<!-- A state of the pages in the customer's own words: the blocks around what the page does (card 7B2A7130). -->
{#snippet ownState(p: Page)}
  {@const c = p.controls ?? {}}
  <div class="reader-page" data-testid="page-content">{@html named(p.html, true)}</div>
  {#if stateKind === 'page_confirm' || stateKind === 'page_tag_confirm'}
    <p class={absatz} role="status">{named(manual ? c.prompt : c.waiting)}</p>
    {#if stateKind === 'page_confirm' || !manual}<div bind:this={checkBox}></div>{/if}
    {#if manual}
      <form method="post" class="mt-7" onsubmit={stateKind === 'page_confirm' ? bestaetigen : vormerken}>
        <Button type="submit" class={knopf} disabled={sendet}>{named(c.button)}</Button>
      </form>
    {/if}
  {:else if stateKind === 'page_unsub'}
    <form method="post" action={`${basis}/unsubscribe?token=${encodeURIComponent(token)}`} class="mt-7" onsubmit={abmelden}>
      <Button type="submit" class={knopf} disabled={sendet}>{named(c.button)}</Button>
    </form>
  {:else if stateKind === 'page_tag_leave'}
    {#if tagSubscribed && c.prompt}<p class={absatz}>{named(c.prompt)}</p>{/if}
    <form method="post" class="mt-7" onsubmit={vormerken}>
      <Button type="submit" class={knopf} disabled={sendet}>{named(c.button)}</Button>
    </form>
    {#if tagSubscribed}
      <form method="post" action={`${basis}/unsubscribe?token=${encodeURIComponent(token)}`} class="mt-3" onsubmit={abmelden}>
        <Button type="submit" variant="outline" class={knopf.replace('hover:bg-primary-hover ', '')} disabled={sendet}>{named(c.second_button)}</Button>
      </form>
    {/if}
  {:else if stateKind === 'page_unsub_request' || stateKind === 'page_unsub_invalid'}
    {@render linkFields(named(c.email_label), named(c.button))}
  {:else if stateKind === 'page_busy' || stateKind === 'page_busy_unsub'}
    <p class={absatz}>{named(retryHour ? c.alternative : c.prompt)}</p>
    <p><Button href={`${basis}/${stateKind === 'page_busy' ? 'subscribe' : 'unsubscribe'}`} class={knopf}>{named(c.button)}</Button></p>
  {:else if stateKind === 'page_error'}
    {#if !vormerkung && !signupOff}<p><Button href={`${basis}/subscribe`} class={knopf}>{named(c.button)}</Button></p>{/if}
  {:else if stateKind === 'page_not_found'}
    <p class={absatz}>{named(signupOff ? c.alternative : c.prompt)}</p>
    {#if !signupOff}<p><Button href={`${basis}/subscribe`} class={knopf}>{named(c.button)}</Button></p>{/if}
  {:else if stateKind === 'page_tag_invalid'}
    <p class={absatz}>{named(vormerkung === 'abmelden' ? c.alternative : c.prompt)}</p>
  {/if}
  {#if p.after}<div class="reader-page mt-7" data-testid="page-after">{@html named(p.after, true)}</div>{/if}
{/snippet}

<main class="flex min-h-screen justify-center px-4 py-[clamp(16px,6vh,72px)]">
  <Card
    class={`h-fit w-full max-w-xl gap-0 rounded-xl border border-border p-[clamp(24px,6vw,48px)] text-[1.0625rem] shadow-(--schatten) ring-0 [&>:last-child]:mb-0 ${topLogo ? 'pt-0' : ''}`}
  >
    {#if topLogo}
      <!-- Flush at the top edge, half its width from the left edge of the card, unless the page says otherwise. -->
      <p class="mb-7" data-testid="marke" style:margin-left={topAlign === 'left' && topLogo.width <= 180 ? `calc(${topLogo.width / 2}px - clamp(24px, 6vw, 48px))` : null}>
        <svelte:element this={whole?.top?.link ? 'a' : 'span'} href={whole?.top?.link || undefined} class="block">
          <!-- An own logo for dark backgrounds replaces the white field behind the light one. -->
          <picture>
            {#if topLogo.dark_src}<source media="(prefers-color-scheme: dark)" srcset={topLogo.dark_src} />{/if}
            <img class="block h-auto max-w-full {topAlign === 'center' ? 'mx-auto' : topAlign === 'right' ? 'ml-auto' : ''} {topLogo.dark_src ? '' : 'dark:bg-white'}" src={topLogo.src} alt={topLogo.alt} width={topLogo.width} height={topLogo.height} />
          </picture>
        </svelte:element>
      </p>
    {:else if !whole || whole.top}
      <!-- On the signup page a preset or repeated sender would double the heading. -->
      {#if !(ansicht === 'anmelden' && sameAsHeading)}
        <p class="mb-7 text-lg font-bold text-primary" data-testid="marke">{absender || ' '}</p>
      {/if}
    {/if}

    {#if ansicht === 'laden'}
      <p class="text-muted-foreground" aria-live="polite">Einen Moment bitte …</p>
    {:else}
      <h1
        bind:this={ueberschrift}
        tabindex="-1"
        class="mb-3 text-[clamp(1.5rem,5.5vw,2rem)] leading-tight font-bold break-words hyphens-auto outline-none"
      >
        {@render ungetrennt(kopf)}
      </h1>
    {/if}

    {#if own}
      {@render ownState(own)}
    {:else if ansicht === 'anmelden' && signup}
      {#if signup.above}<div class="reader-page" data-testid="signup-above">{@html signup.above}</div>{/if}
      <form method="post" novalidate action={`${basis}/subscribe`} class="mt-7" onsubmit={anmelden}>
        {#if mehrere}
          <fieldset class="mb-6" aria-describedby={errorField === 'newsletter' ? 'error' : undefined}>
            <legend class="mb-2 font-semibold">
              {@render ungetrennt(several.legend)}
            </legend>
            <div class="divide-y divide-border rounded-lg border border-border px-4">
              {#each angezeigt as n (n.kennung)}
                <div class="grid grid-cols-[auto_1fr] items-start gap-3.5 py-4">
                  <Checkbox
                    id={`nl-${n.kennung}`}
                    checked={gewaehlt.includes(n.kennung)}
                    onCheckedChange={(an) => waehle(n.kennung, an)}
                    aria-invalid={errorField === 'newsletter' ? 'true' : undefined}
                    class={haken}
                  />
                  <Label for={`nl-${n.kennung}`} class="block cursor-pointer text-[1.0625rem] leading-normal font-normal">
                    <span class="block font-semibold break-words">{n.name}</span>
                    {#if n.beschreibung}<span class="block text-muted-foreground">{@render ungetrennt(n.beschreibung)}</span>{/if}
                  </Label>
                </div>
              {/each}
            </div>
            {#if !weitereZeigen}
              <button type="button" class={`${link} mt-3 min-h-11 cursor-pointer`} onclick={() => (weitereZeigen = true)}>
                {signup.choice_more || 'Weitere Newsletter anzeigen'}
              </button>
            {/if}
          </fieldset>
          {@render emailFeld()}
          <div class="mb-7"></div>
        {:else}
          {@render emailFeld()}
          <div class="mt-6 mb-7 grid grid-cols-[auto_1fr] items-start gap-3.5">
            <Checkbox
              id="einwilligung"
              name="einwilligung"
              value="ja"
              bind:checked={einwilligung}
              onCheckedChange={(an) => corrected('einwilligung', an === true)}
              aria-invalid={errorField === 'einwilligung' ? 'true' : undefined}
              aria-describedby={errorField === 'einwilligung' ? 'error' : undefined}
              class={haken}
            />
            <Label for="einwilligung" class="block cursor-pointer text-[1.0625rem] leading-normal font-normal" data-testid="consent">
              {@render ungetrennt(`${signup.consent} ${signup.consent_hint}`)}
            </Label>
          </div>
        {/if}
        <div class="versteckt" aria-hidden="true">
          <label for="website">Dieses Feld bitte leer lassen</label>
          <input type="text" id="website" name="website" bind:value={website} tabindex="-1" autocomplete="off" />
        </div>
        {#if schutz}
          <!-- Nothing of the check shows here: screen readers hear its success, its errors come up in the line under the button
               (and, if the newsletter wants it, its status too: status_line, card 4E74AE45). -->
          <div class="sr-only" data-testid="schutz">
            <div bind:this={schutzFeld}></div>
            <span role="status" data-testid="check-done">{checkDone}</span>
          </div>
        {/if}
        <!-- As wide as the email field, on desktop too. -->
        <Button type="submit" class={`${knopf} sm:w-full`} disabled={sendet}>{@render ungetrennt(signup.button)}</Button>
        {@render errorLine()}
      </form>
      {#if mehrere}
        <p class="mt-5 text-[0.975rem] text-muted-foreground">
          {@render ungetrennt(several.note)}
        </p>
      {/if}
      {#if signup.below}<div class="reader-page mt-7" data-testid="signup-below">{@html signup.below}</div>{/if}
    {:else if ansicht === 'danke' || ansicht === 'bestaetigt'}
      {@render pageContent()}
    {:else if ansicht === 'schon-bestaetigt'}
      <p class={absatz}>Alles ist bereits bestätigt. Sie müssen nichts weiter tun.</p>
    {:else if ansicht === 'angemeldet'}
      <p class={absatz}>
        Ihre Anmeldung ist eingegangen. Ab jetzt erhalten Sie unseren Newsletter{topic ? ' mit ' : ''}{@render ungetrennt(topic)}.
      </p>
      <p class={leise}>
        Haben Sie sich früher abgemeldet? Dann haben wir Ihnen eine <span class="whitespace-nowrap">E-Mail</span> geschickt; erst der Klick darin meldet Sie wieder an.
        Abmelden können Sie sich jederzeit über den Link in jeder <span class="whitespace-nowrap">E-Mail</span>.
      </p>
    {:else if ansicht === 'bestaetigen'}
      <!-- A live region: the change from waiting to the button is read out (the heading keeps the focus). -->
      <p class={absatz} role="status">
        {#if manual}
          Bitte bestätigen Sie Ihre Anmeldung {newsletter ? `für den Newsletter „${newsletter}“ ` : ''}mit dem Knopf.
        {:else}
          Einen Moment, Ihre Anmeldung {newsletter ? `für den Newsletter „${newsletter}“ ` : ''}wird bestätigt …
        {/if}
      </p>
      <div bind:this={checkBox}></div>
      {#if manual}
        <form method="post" class="mt-7" onsubmit={bestaetigen}>
          <Button type="submit" class={knopf} disabled={sendet}>Anmeldung bestätigen</Button>
        </form>
      {/if}
    {:else if ansicht === 'abmelden'}
      <p class={absatz}>
        Möchten Sie {newsletter ? `den Newsletter „${newsletter}“` : newsletterVon} nicht mehr erhalten? Dann klicken Sie bitte auf den Knopf.
      </p>
      <!-- Without JavaScript the button sends the form straight to the unsubscribe link (handled by the program). -->
      <form method="post" action={`${basis}/unsubscribe?token=${encodeURIComponent(token)}`} class="mt-7" onsubmit={abmelden}>
        <Button type="submit" class={knopf} disabled={sendet}>Abmelden</Button>
      </form>
    {:else if ansicht === 'abgemeldet'}
      {@render pageContent()}
      {#if alleAbgemeldet}
        <p class={absatz}>{page?.whole?.others?.done ?? 'Sie sind jetzt auch von allen anderen Newslettern abgemeldet.'}</p>
      {/if}
      {#if weitere.length && (!page?.whole || page.whole.others)}
        <div class="mb-5 rounded-lg border border-border p-4">
          <p class="mb-2 font-semibold">{page?.whole?.others?.title ?? 'Sie erhalten noch:'}</p>
          <ul class="mb-4 text-muted-foreground">
            {#each weitere as name, i (i)}<li class="break-words">{name}</li>{/each}
          </ul>
          <form method="post" onsubmit={(e) => abmelden(e, true)}>
            <Button type="submit" class={knopf} disabled={sendet}>{page?.whole?.others?.button ?? 'Auch von allen anderen Newslettern abmelden'}</Button>
          </form>
        </div>
      {/if}
      {#if page?.whole?.after}<div class="reader-page" data-testid="page-after">{@html page.whole.after}</div>{/if}
    {:else if ansicht === 'geschlossen'}
      <p class={absatz}>Hier ist gerade keine Anmeldung möglich.</p>
    {:else if ansicht === 'vormerkung-bestaetigen' || ansicht === 'vormerkung-austragen'}
      {#if ansicht === 'vormerkung-austragen'}
        <p class={absatz}>{tag ? `Zu „${tag}“` : 'Dazu'} bekommen Sie dann keine Mails mehr.{tagSubscribed ? ' Ihr Newsletter-Abo bleibt bestehen.' : ''}</p>
      {:else if tag}
        <p class={absatz}>{tag}</p>
      {/if}
      {#if ansicht === 'vormerkung-bestaetigen'}
        <p class={absatz} role="status">{manual ? 'Bitte bestätigen Sie Ihren Eintrag mit dem Knopf.' : 'Einen Moment, Ihr Eintrag wird bestätigt …'}</p>
      {/if}
      {#if ansicht === 'vormerkung-bestaetigen' && !manual}
        <div bind:this={checkBox}></div>
      {:else}
        <form method="post" class="mt-7" onsubmit={vormerken}>
          <Button type="submit" class={knopf} disabled={sendet}>{ansicht === 'vormerkung-bestaetigen' ? 'Bestätigen' : 'Nur diese Mails beenden'}</Button>
        </form>
        {#if ansicht === 'vormerkung-austragen' && tagSubscribed}
          <!-- The same link also ends the newsletter; without JavaScript the program answers it. -->
          <form method="post" action={`${basis}/unsubscribe?token=${encodeURIComponent(token)}`} class="mt-3" onsubmit={abmelden}>
            <Button type="submit" variant="outline" class={knopf.replace('hover:bg-primary-hover ', '')} disabled={sendet}>Auch vom Newsletter abmelden</Button>
          </form>
        {/if}
      {/if}
    {:else if ansicht === 'vormerkung-bestaetigt' || ansicht === 'vormerkung-ausgetragen'}
      <p class={leise}>Sie können diese Seite schließen.</p>
    {:else if ansicht === 'vormerkung-ungueltig'}
      <p class={absatz}>
        {#if vormerkung === 'bestaetigen'}
          Bitte tragen Sie sich auf der Website noch einmal ein.
        {:else}
          Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.
        {/if}
      </p>
    {:else if ansicht === 'abmeldelink'}
      {@render linkFormular(false)}
    {:else if ansicht === 'abmeldelink-danke'}
      <p class={absatz}>
        Wenn diese Adresse für unseren Newsletter angemeldet ist, haben wir Ihnen eine <span class="whitespace-nowrap">E-Mail</span> mit einem
        Abmelde-Link geschickt. Bitte klicken Sie auf den Link darin.
      </p>
      <p class={leise}>Keine <span class="whitespace-nowrap">E-Mail</span> bekommen? Bitte schauen Sie auch im Spam-Ordner nach.</p>
    {:else if ansicht === 'link-ungueltig'}
      {#if art === 'abmelden'}
        <p class={absatz}>Wir können diesen Abmelde-Link leider nicht zuordnen.</p>
        {@render linkFormular(true)}
      {:else}
        {@render pageContent()}
      {/if}
    {:else if ansicht === 'zuviele' && zuvieleBei === 'abmeldelink'}
      <p class={absatz}>
        {retryHour ? 'Zurzeit gehen zu viele Anfragen ein.' : 'Von Ihrem Internetanschluss kamen gerade sehr viele Anfragen.'} Bitte versuchen Sie es in {retryHour ? 'einer Stunde' : 'einer Minute'} erneut.
      </p>
      <p><Button href={`${basis}/unsubscribe`} class={knopf}>Zurück zum Formular</Button></p>
    {:else if ansicht === 'zuviele'}
      <p class={absatz}>
        {retryHour ? 'Zurzeit gehen zu viele Anmeldungen ein. Ihre Adresse wurde noch nicht eingetragen.' : 'Von Ihrem Internetanschluss kamen gerade sehr viele Anmeldungen.'} Bitte versuchen Sie es in {retryHour ? 'einer Stunde' : 'einer Minute'} erneut.
      </p>
      <p><Button href={`${basis}/subscribe`} class={knopf}>Zur Anmeldung</Button></p>
    {:else if ansicht === 'stoerung'}
      <p class={absatz}>Gerade gibt es eine Störung bei uns. Bitte versuchen Sie es später noch einmal.</p>
      {#if !vormerkung && !signupOff}<p><Button href={`${basis}/subscribe`} class={knopf}>Zur Anmeldung</Button></p>{/if}
    {:else if ansicht === 'unbekannt'}
      {#if signupOff}
        <p class={absatz}>Diese Seite gibt es leider nicht. Bitte prüfen Sie die Adresse.</p>
      {:else}
        <p class={absatz}>
          Diese Seite gibt es leider nicht. Bitte prüfen Sie die Adresse oder melden Sie sich hier für unseren Newsletter
          an.
        </p>
        <p><Button href={`${basis}/subscribe`} class={knopf}>Zur Anmeldung</Button></p>
      {/if}
    {/if}

    {#if ansicht !== 'laden' && !whole && (rechtliches.length || Object.keys(contact).length)}
      <footer class="mt-8 text-sm text-muted-foreground">
        {#if Object.keys(contact).length}
          <address class="mb-2 break-words not-italic" data-testid="contact">
            {#each [contact.name, contact.street, contact.city] as line}{#if line}<span class="block">{line}</span>{/if}{/each}
            {#if contact.phone}<span class="block">Telefon: <a class={link} href={dial(contact.phone)}>{contact.phone}</a></span>{/if}
            {#if contact.email}<span class="block">E-Mail: <a class={link} href={`mailto:${contact.email}`}>{contact.email}</a></span>{/if}
            {#if contact.website}<a class={`${link} block`} href={contact.website} target="_blank" rel="noopener">{contact.website.replace(/^https:\/\//, '').replace(/\/$/, '')}</a>{/if}
          </address>
        {/if}
        {#if rechtliches.length}
          <nav aria-label="Rechtliches" class="flex flex-wrap gap-x-6 gap-y-1">
            {#each rechtliches as l (l.name)}
              <!-- New tab: the address entered in the form stays. -->
              <a class={`${link} inline-block py-1`} href={l.adresse} target="_blank" rel="noopener">{l.name}</a>
            {/each}
          </nav>
        {/if}
      </footer>
    {/if}
  </Card>
</main>
