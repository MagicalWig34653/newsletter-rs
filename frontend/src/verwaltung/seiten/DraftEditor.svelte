<script lang="ts">
  // One draft: subject as the title, the mail, and the column "Versand" with only the next step; what is needed
  // seldom stands in "⋯" or under "Erweitert" (card BB05585F). A draft saves by itself; creating it
  // and correcting a paused send stay deliberate clicks. `resume`: the same editor for a paused campaign, with test
  // and resume instead of test and release.
  import { onMount, setContext, untrack, tick } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { ArrowLeft, BookmarkPlus, Check, ChevronDown, History } from '@lucide/svelte';
  import MoreMenu from '../MoreMenu.svelte';
  import PickTemplate from '../PickTemplate.svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, href, leave, zahl, zeit, germanMoment, readAfter } from '../api.svelte';
  import { allIds, fromServer, noTags, pickedKey, type AudienceTag, type Bucket, type Excluded, type Picked, type TagChoice } from '../audience';
  import { Autosave, type SaveResult } from '../draft-autosave.svelte';
  import { GRACE_MS, LeftDraft, leftDrafts } from '../left-drafts.svelte';
  import Assign from '../Assign.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import ColumnCue from '../ColumnCue.svelte';
  import DeleteDrafts, { deletionMessage, type Deletion } from '../DeleteDrafts.svelte';
  import DraftRecipients from '../DraftRecipients.svelte';
  import DraftRelease from '../DraftRelease.svelte';
  import { proposal, sendAt } from '../send-time';
  import Feld from '../Feld.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import SaveTemplate from '../SaveTemplate.svelte';
  import SpamCheck from '../SpamCheck.svelte';
  import Vorschau from '../Vorschau.svelte';
  import MailEditor, { type EditorSave } from '../mail-editor/MailEditor.svelte';
  import TextVersion from '../mail-editor/TextVersion.svelte';
  import TextEdit from '../mail-editor/TextEdit.svelte';
  import DraftVersions from '../mail-editor/DraftVersions.svelte';
  import { footerMarks, type Block } from '../mail-editor/blocks';
  import type { ReportLeft } from '../mail-editor/typed';

  let { id: routeId, resume = false }: { id: string; resume?: boolean } = $props();
  // The address changes before this page is torn down. What is saved while leaving still belongs to the draft shown here.
  let id = $state(untrack(() => routeId));
  $effect.pre(() => {
    if (routeId) id = routeId;
  });
  let settings = $state<HTMLElement>();
  let spamBox = $state<HTMLElement>();
  let spamVerdict = $state('');
  const neu = $derived(id === 'new');

  type MailServer = { id: number; bezeichnung: string; absender_name: string; absender_adresse: string; standard: boolean };
  type Saved = { at: string; by: string | null } | null;
  type V = { id: number; betreff: string; status: string; angelegt: string; text: string; html: string | null; getestet: boolean; mailserver: MailServer | null; tags: AudienceTag[]; buckets: Record<Bucket, AudienceTag[]>; audience_sentence: string | null; revision: string; saved: Saved; blocks: Block[] | null; text_manual: boolean };
  type Daten = { versand: V; empfaenger_bei_freigabe: number; excluded: Excluded[]; bericht: { sent: number; pending: number; release_pending: boolean } };
  type State = { revision: string; saved: Saved; getestet: boolean };
  type Content = { betreff: string; text: string; html: string | null; blocks: string | null; textManual: boolean; tags: Picked };

  // The column „Versand“ stands beside the mail from 1280 px on (Tailwind xl).
  const wide = new MediaQuery('min-width: 1280px');
  let d = $state<Daten | null>(null);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let betreff = $state('');
  let text = $state('');
  let html = $state('');
  // Blocks of the mail builder; null for pasted HTML or text only. The server builds HTML and text from them.
  let blocks = $state<Block[] | null>(null);
  let blocksIncomplete = $state(false);
  // Typed under „Text ändern“ and not in the mail yet: counts as not stored for test mail, release and leaving.
  let unstored = $state<'typing' | 'failed' | null>(null);
  let typedLeft: Promise<boolean> | undefined;
  setContext<ReportLeft>('mail-typed-left', (stored) => (typedLeft = stored));
  let textManual = $state(false);
  let versionsOpen = $state(false);
  let picked = $state<Picked>(noTags());
  let mayChoose = $state<boolean | null>(null);
  let tagsFailed = $state(false);
  let choices = $state<TagChoice[]>([]);
  let feldFehler = $state<Record<string, string>>({});
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);
  /** A refused code of the test mail, shown at its field. */
  let codeError = $state<string | null>(null);
  let senderWarning = $state<string | null>(null);
  let busy = $state(false);
  let code = $state('');
  // Said by the page before ("copied as a new draft").
  let note = $state<string | null>(null);
  // What the server holds, as far as this page knows; `revision` is the version the fields were loaded from.
  let base = $state<Content>({ betreff: '', text: '', html: null, blocks: null, textManual: false, tags: noTags() });
  let revision = '';
  let saved = $state<Saved>(null);
  let failure = $state('');
  let conflict = $state<Saved>(null);
  let conflictBox = $state<HTMLElement>();
  // "Erweitert": the text version and the mail server. Null until the person or the mail decides.
  let advancedOpen = $state<boolean | null>(null);
  let editor = $state<ReturnType<typeof MailEditor>>();
  let blockOpen = $state(false);
  let blockSlot = $state<HTMLElement>();
  let barHeight = $state(0);
  let now = $state(Date.now());
  let destroyed = false;

  const bearbeitbar = $derived(app.darf('versand.bearbeiten'));
  const savedTags = $derived(d?.versand.tags ?? []);
  const savedLabel = $derived(d?.versand.audience_sentence ?? null);
  const savedGone = $derived(savedTags.some((t) => t.name === null));
  // The server refuses every change to a tag draft without rights for all newsletters, so none is offered.
  const locked = $derived(savedTags.length > 0 && mayChoose === false);
  const editable = $derived(bearbeitbar && !locked);

  // The list shows what became of it: this page has nothing left to show, and nothing is saved any more.
  function deleted(result: Deletion) {
    autosave.reset();
    app.meldung = deletionMessage(result);
    geheZu('/drafts');
  }
  function templateSaved(name: string) {
    note = `Als Vorlage „${name}“ gespeichert. Beim nächsten neuen Newsletter legt „Aus Vorlage“ daraus einen Entwurf an.`;
  }
  // A function too: a page that was left still saves, and a derived value of it would no longer follow.
  const audienceDiffers = () => !resume && !!mayChoose && pickedKey(picked) !== pickedKey(base.tags);
  const audienceChanged = $derived(audienceDiffers());
  const nobody = $derived(savedTags.length > 0 && d?.empfaenger_bei_freigabe === 0);
  const htmlContent = () => (html.trim() ? html : null);
  const blocksJson = () => (blocks ? JSON.stringify(blocks) : null);
  const dirty = () =>
    betreff !== base.betreff || text !== base.text || blocksJson() !== base.blocks || textManual !== base.textManual || (!blocks && htmlContent() !== base.html) || audienceDiffers();

  const autosave = new Autosave(dirty, save);
  // A draft saves by itself; a paused send only on the button, each of its versions stops it until a new test mail.
  const automatic = $derived(!neu && !resume && editable);
  $effect(() => {
    void [betreff, text, html, blocksJson(), textManual, pickedKey(picked), mayChoose];
    // The state of the save is not a reason to run again: only a change of the content is.
    if (automatic && d) untrack(() => autosave.changed());
  });
  const unsaved = $derived(unstored === 'failed' || (resume ? dirty() || !!unstored : autosave.state === 'failed' || autosave.state === 'invalid' || autosave.state === 'conflict'));
  const pending = $derived(!!unstored || dirty() || autosave.state !== 'saved');
  const tested = $derived(!!d?.versand.getestet && !pending);
  // A change after a test mail voids it: the bar goes back to "Test-Mail", and the person is told why.
  let wasTested = false;
  let voidedByChange = $state(false);
  $effect(() => {
    if (tested) voidedByChange = false;
    else if (wasTested) voidedByChange = true;
    wasTested = tested;
  });

  const ago = (at: string) => {
    const minutes = Math.floor((now - new Date(at).getTime()) / 60000);
    if (minutes < 1) return 'gerade eben';
    if (minutes < 60) return minutes === 1 ? 'vor 1 Minute' : `vor ${minutes} Minuten`;
    return `am ${zeit(at)}`;
  };
  const saveText = $derived.by(() => {
    if (unsaved && !resume) return 'Nicht gespeichert';
    if (autosave.state === 'saving' || (resume && busy)) return 'Wird gespeichert …';
    if (autosave.state === 'pending' || unstored === 'typing' || (resume && dirty())) return 'Noch nicht gespeichert';
    if (!saved) return 'Alles gespeichert';
    return `Zuletzt gespeichert ${ago(saved.at)}${saved.by ? ` von ${saved.by}` : ''}`;
  });
  // The one save button of the page, in the editor's toolbar. A draft also saves by itself; the button and
  // Ctrl/Cmd+S save at once. A new draft is created with it, a paused send is saved only with it.
  const editorSave = $derived.by((): EditorSave => {
    // A refused save is explained beside the editor, so it must leave fullscreen (`problem`).
    const refused = Object.keys(feldFehler).length > 0 || message?.art === 'fehler';
    if (neu) return { label: 'Entwurf anlegen', status: refused ? 'Nicht angelegt, Hinweis siehe unten' : '', disabled: busy || mayChoose === null, done: false, problem: refused, onsave: () => void submit() };
    const open = resume ? dirty() : autosave.state !== 'saved' && autosave.state !== 'saving' && autosave.state !== 'conflict';
    const answered = kept && !open && autosave.state === 'saved';
    return {
      label: open || autosave.state === 'saving' ? 'Speichern' : autosave.state === 'conflict' ? 'Speichern' : answered ? 'Fassung gesichert' : resume ? 'Gespeichert' : 'Fassung festhalten',
      keeps: !resume && !open && autosave.state === 'saved' && !answered,
      status: resume && refused ? 'Nicht gespeichert' : answered ? 'Als Fassung gesichert, zu finden unter „Frühere Fassungen“.' : saveText,
      // Also when saved already: pressing keeps this state as an earlier version (`pressed`).
      disabled: busy || autosave.state === 'saving' || (resume && !open),
      done: !open && autosave.state === 'saved' && !unstored,
      answered,
      problem: resume ? refused || autosave.state === 'conflict' : unsaved,
      onsave: () => {
        pressed = true;
        void (resume ? submit() : autosave.run(true));
      },
    };
  });

  const content = (v: V): Content => ({ betreff: v.betreff, text: v.text, html: v.html?.trim() ? v.html : null, blocks: v.blocks ? JSON.stringify(v.blocks) : null, textManual: v.text_manual, tags: fromServer(v.buckets) });

  /** Loads the draft. `fresh` puts the server's content into the fields; otherwise only what surrounds it changes. */
  /** `afterTest`: the test mail builds a mail from blocks again with what „Medien“ holds now (a description added a
   *  moment ago); that new HTML is taken over when nothing else differs, so it is no change by somebody else. */
  async function laden(fresh = false, afterTest = false) {
    fehler = null;
    const r = await anfrage<Daten>('GET', `campaigns/${encodeURIComponent(id)}`);
    if (destroyed) return;
    if (r.status !== 200) {
      // Only the surroundings were to be refreshed: what is in the editor stays on the screen.
      if (d && !fresh && (r.status === 0 || r.status >= 500)) return;
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Entwurf gibt es nicht.' : r.fehler;
      return;
    }
    // Released ones belong to the sends; only a paused one can still be changed there.
    const v = r.daten.versand;
    if (v.status !== (resume ? 'paused' : 'draft')) return geheZu(v.status === 'draft' ? `/drafts/${id}` : `/campaigns/${id}`, true);
    const first = !d;
    d = r.daten;
    if (first || fresh) {
      base = content(v);
      betreff = base.betreff;
      text = base.text;
      html = base.html ?? '';
      blocks = v.blocks;
      textManual = v.text_manual;
      picked = structuredClone($state.snapshot(base.tags));
      revision = v.revision;
      saved = v.saved;
      autosave.reset();
    } else if (afterTest && v.revision !== revision) {
      const c = content(v);
      if (c.blocks && c.blocks === blocksJson() && c.betreff === betreff && c.textManual === textManual && (textManual ? c.text === text : true)) {
        base = { ...base, html: c.html, text: c.text };
        html = c.html ?? '';
        text = c.text;
        revision = v.revision;
        saved = v.saved;
      }
    }
  }

  // Without rights for all newsletters the list stays empty.
  async function loadTags() {
    tagsFailed = false;
    const r = await anfrage<{ allowed: boolean; tags: TagChoice[] }>('GET', `campaigns/tags${neu ? '' : `?versand=${id}`}`);
    if (r.status !== 200) {
      tagsFailed = true;
      return;
    }
    choices = r.daten.tags;
    mayChoose = r.daten.allowed;
  }

  // With blocks the server builds the HTML; what the canvas showed is only its copy.
  const payload = () => ({ betreff, text, html: blocks ? null : htmlContent(), blocks, text_manual: textManual });
  const audience = () => ({ tags_all: picked.all, tags_any: picked.any, tags_none: picked.none });

  // Sent and not answered with success: under way now, and earlier ones without a usable answer.
  let sending: Content | null = null;
  let unanswered: Content[] = [];

  // Set by the save button and Ctrl/Cmd+S: that save keeps the earlier state as a version (`draft_versions`).
  let pressed = false;
  // Said on the button for a moment after it kept this state, until the content changes.
  let kept = $state(false);
  let keptTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    void [betreff, text, html, blocksJson(), textManual, pickedKey(picked)];
    kept = false;
  });
  async function save(): Promise<SaveResult> {
    const wasPressed = pressed || resume;
    const byButton = pressed;
    pressed = false;
    const sent: Content = { betreff, text, html: blocks ? base.html : htmlContent(), blocks: blocksJson(), textManual, tags: structuredClone($state.snapshot(picked)) };
    // The audience goes along only when it was changed: a deleted tag in it must not block saving the text.
    const audienceSent = audienceDiffers();
    const tags = audienceSent ? audience() : {};
    sending = sent;
    const r = await anfrage<State & { conflict?: Saved; feld?: string }>('POST', `campaigns/${id}`, { ...payload(), ...tags, base: revision, pressed: wasPressed });
    sending = null;
    // No usable answer: the server may have stored it all the same.
    if (r.status === 0 || r.status >= 500) unanswered = [...unanswered, sent];
    if (r.status === 200) {
      unanswered = [];
      base = audienceSent ? sent : { ...sent, tags: base.tags };
      revision = r.daten.revision;
      saved = r.daten.saved;
      now = Date.now();
      if (d) d.versand.getestet = r.daten.getestet;
      feldFehler = {};
      message = null;
      if (byButton && !resume) {
        kept = true;
        clearTimeout(keptTimer);
        keptTimer = setTimeout(() => (kept = false), 4000);
      }
      // Numbers, sender line and spam assessment follow the stored draft.
      if (!destroyed) void Promise.all([laden(), loadTags()]);
      return 'saved';
    }
    if (r.status === 409 && r.daten.conflict !== undefined) {
      // Somebody else, or an own request whose answer never came.
      // Not once another editor of this draft has taken over: then nothing may be sent from here any more.
      if (!autosave.stopped && (await ownVersionStored())) {
        pressed = byButton;
        return save();
      }
      conflict = r.daten.conflict;
      // A paused send is saved on its button, not by the autosave: say it here, the message is the same.
      if (resume) {
        autosave.state = 'conflict';
        message = null;
        // „Speichern“ is pressed far from the message, on a phone a screen or more: bring it into view.
        void tick().then(() => conflictBox?.scrollIntoView({ block: 'center' }));
      }
      return 'conflict';
    }
    if (r.status === 422 && typeof r.daten.feld === 'string') {
      feldFehler = { [r.daten.feld]: r.fehler ?? '' };
      return 'invalid';
    }
    // „Bitte später noch einmal versuchen“ would contradict the automatic retry named next to it.
    failure = (r.fehler ?? 'Keine Verbindung zum Server.').replace(' Bitte später noch einmal versuchen.', '');
    // Released or removed in the meantime: show where it went.
    if (!destroyed && (r.status === 409 || r.status === 404)) void laden();
    return 'failed';
  }

  /** The server holds what this page sent before: from then on that version is the one to save onto. */
  async function ownVersionStored(): Promise<boolean> {
    if (!unanswered.length) return false;
    const r = await anfrage<Daten>('GET', `campaigns/${encodeURIComponent(id)}`);
    if (r.status !== 200) return false;
    const now = content(r.daten.versand);
    const key = (c: Content) => JSON.stringify([c.betreff, c.textManual, c.blocks, !c.blocks || c.textManual ? c.text : null, c.blocks ? null : c.html]);
    const own = unanswered.find((c) => key(c) === key(now) && pickedKey(c.tags) === pickedKey(now.tags));
    if (!own) return false;
    unanswered = [];
    base = now;
    revision = r.daten.versand.revision;
    return true;
  }

  /** Writes this page's content over the newer version, after the person chose to. */
  async function keepMine() {
    const r = await anfrage<Daten>('GET', `campaigns/${encodeURIComponent(id)}`);
    if (r.status !== 200) return;
    revision = r.daten.versand.revision;
    conflict = null;
    autosave.reset();
    // A paused send never saves or retries by itself.
    if (resume) return void (await submit());
    autosave.changed();
    await autosave.run();
  }

  async function reload() {
    conflict = null;
    feldFehler = {};
    message = null;
    await laden(true);
  }

  async function submit() {
    busy = true;
    message = null;
    if (neu) {
      feldFehler = {};
      const r = await anfrage('POST', 'campaigns', { ...payload(), ...(mayChoose ? audience() : {}) });
      busy = false;
      if (r.status === 200) return geheZu(`/drafts/${r.daten.id}`, true);
      if (r.status === 422 && typeof r.daten.feld === 'string') {
        feldFehler = { [r.daten.feld]: r.fehler ?? '' };
      } else message = { art: 'fehler', text: r.fehler ?? '' };
      return;
    }
    // Paused send: saved on this button only.
    const result = await save();
    busy = false;
    if (result === 'saved') message = { art: 'ok', text: 'Gespeichert. Vor dem Fortsetzen bitte eine neue Test-Mail schicken.' };
    else if (result === 'failed') message = { art: 'fehler', text: failure };
  }

  async function test() {
    busy = true;
    // The test mail shows what is stored, so store first.
    if (resume) {
      if (dirty() && (await save()) !== 'saved') return void (busy = false);
    } else if (!(await autosave.flush())) return void (busy = false);
    message = null;
    codeError = null;
    const r = await anfrage<{ an?: string; doppelt?: boolean; sender_warning?: string | null }>('POST', `campaigns/${id}/test`);
    busy = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      senderWarning = r.daten.sender_warning ?? null;
      const what = resume ? 'zum Fortsetzen' : 'zum Senden';
      message = r.daten.doppelt
        ? { art: 'ok', text: `Die Test-Mail ist schon unterwegs. Darin steht der Code ${what}.` }
        // Before a release the code field below already says where the code is; the column has no line to spare.
        : { art: 'ok', text: `Geschickt an ${r.daten.an}.${resume ? ` Darin steht der Code ${what}.` : ''}` };
      code = '';
      await laden(false, true);
    } else message = { art: 'fehler', text: r.fehler ?? '' };
  }

  let sendTime = $state(proposal());

  async function release(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    message = null;
    codeError = null;
    const later = resume ? null : sendAt(sendTime);
    const r = await anfrage<{ sendungen: number; scheduled_at?: string | null }>('POST', `campaigns/${id}/${resume ? 'resume' : 'release'}`, { code: code.trim(), ...(later ? { send_at: later } : {}) });
    busy = false;
    if (r.status === 200) {
      code = '';
      // Released means: from now on a send. The person sees its progress there.
      const released = `Gestartet. ${r.daten.sendungen === 1 ? '1 Mail wird' : `${zahl(r.daten.sendungen)} Mails werden`} nach und nach gesendet.`;
      const planned = r.daten.scheduled_at ? `Geplant. Der Newsletter geht ${germanMoment(r.daten.scheduled_at)} an ${r.daten.sendungen === 1 ? '1 Empfänger' : `${zahl(r.daten.sendungen)} Empfänger`}.` : null;
      app.meldung = { art: 'ok', text: resume ? 'Der Versand läuft mit der neuen Fassung weiter.' : (planned ?? released) };
      geheZu(`/campaigns/${id}`, true);
    } else if (r.fehler?.includes('Code')) codeError = r.fehler;
    else message = { art: 'fehler', text: r.fehler ?? '' };
  }

  /** What a page left with unstored changes holds, so the next editor of this draft carries on from it. */
  function held() {
    return $state.snapshot({ d, base, betreff, text, html, blocks, textManual, picked, mayChoose, choices, saved, revision, unanswered: sending ? [...unanswered, sending] : unanswered });
  }
  // The draft was left while saving failed or hung: it comes back as it was, saved or not.
  const left = untrack(() => (routeId !== 'new' && !resume ? leftDrafts.take<ReturnType<typeof held>>(routeId) : null));
  if (left) {
    d = left.d;
    base = left.base;
    betreff = left.betreff;
    text = left.text;
    html = left.html;
    blocks = left.blocks;
    textManual = left.textManual;
    picked = left.picked;
    mayChoose = left.mayChoose;
    choices = left.choices;
    saved = left.saved;
    revision = left.revision;
    unanswered = left.unanswered;
  }

  onMount(() => {
    if (app.meldung) {
      note = app.meldung.text;
      app.meldung = null;
    }
    if (app.darf('versand.bearbeiten')) void loadTags();
    if (!neu) {
      void laden(!left);
    }
    // Kept for the hand-over: at that point the session may be gone already.
    const owner = app.sitzung?.mandant ? { user: app.sitzung.benutzer.id, newsletter: app.sitzung.mandant.id } : null;
    const clock = setInterval(() => (now = Date.now()), 30000);
    // Set once the person agreed to leave: the reload of the newsletter switcher must not ask a second time.
    let leaving = false;
    // Closing or reloading the tab with something unsaved asks first.
    const beforeUnload = (e: BeforeUnloadEvent) => {
      // `agreed`: the newsletter switcher asked already, its reload must not ask a second time.
      if (!leaving && !leave.agreed && editable && (neu ? dirty() || !!unstored : d && pending)) e.preventDefault();
    };
    window.addEventListener('beforeunload', beforeUnload);
    leave.ask = () => {
      if (!(editable && (neu ? dirty() || !!unstored : unsaved))) return true;
      return (leaving = confirm(neu ? 'Der neue Entwurf ist noch nicht angelegt, die Eingaben gehen verloren. Trotzdem verlassen?' : 'Die letzte Änderung ist noch nicht gespeichert. Trotzdem verlassen?'));
    };
    // Before sign-out and newsletter switch: false if the typed text is not stored within a moment.
    leave.settle = async () => {
      // A failed save was asked about already.
      if (!automatic || !d || unsaved || !pending) return true;
      // Words under „Text ändern“ reach the mail first, then everything is saved.
      const store = async () => (await editor?.storeTyped()) !== false && (await autosave.flush()) && autosave.run();
      return Promise.race([store(), new Promise<boolean>((resolve) => setTimeout(() => resolve(false), GRACE_MS))]);
    };
    return () => {
      // Leaving within the pause after typing still saves, and the next page reads what was saved. Words typed under
      // „Text ändern“ reach the draft first: the editor reports them on its way out, hence the wait of one step.
      if (automatic && d) {
        const writing = !!(unstored || typedLeft) || autosave.state === 'pending' || autosave.state === 'saving';
        // The last run also reports „stored“ when nothing was left to send.
        if (writing) readAfter(Promise.resolve().then(() => typedLeft).then(() => autosave.flush()).then((stored) => stored && autosave.run()));
        // Not stored yet: the next page says so if it stays that way, and leads back here.
        if ((writing || autosave.state !== 'saved') && owner) {
          const entry = new LeftDraft(id, owner, autosave, held, () => betreff.trim() || 'ohne Betreff', () => failure);
          if (typedLeft) {
            entry.arriving = true;
            void typedLeft.finally(() => (entry.arriving = false));
          }
          leftDrafts.hold(entry);
        }
      }
      destroyed = true;
      leave.ask = null;
      leave.settle = null;
      clearInterval(clock);
      window.removeEventListener('beforeunload', beforeUnload);
    };
  });

  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);
  // Only what the column does not say already.
  const after = $derived.by(() => {
    if (resume) return 'Danach läuft der Versand mit der neuen Fassung weiter.';
    if (audienceChanged) return 'Danach geht der Newsletter an die neu gewählten Empfänger.';
    if (savedGone) return 'Senden geht erst, wenn neue Empfänger gewählt sind.';
    return '';
  });
  const releaseLabel = $derived(
    resume ? `Fortsetzen an ${zahl(d?.bericht.pending ?? 0)} offene Empfänger` : audienceChanged ? 'Senden' : `An ${people(d?.empfaenger_bei_freigabe ?? 0)} senden`,
  );
  const hasContent = $derived(!!blocks?.length || !!html.trim() || !!text.trim());
  // A mail that is text only: the text version is the mail, so it stands open.
  const textOnly = $derived(!blocks && !html.trim() && !!text.trim());
  // Once open it stays, also while the text is emptied and typed anew.
  $effect(() => {
    if (textOnly && advancedOpen === null) advancedOpen = true;
  });
  const advanced = $derived(!!feldFehler.text || (advancedOpen ?? false));
  async function showPlain() {
    advancedOpen = true;
    await tick();
  }
  const headStatus = $derived(kept ? 'Als Fassung gesichert, zu finden unter „Frühere Fassungen“.' : /^(Alles|Zuletzt) gespeichert/.test(saveText) ? 'Gespeichert' : saveText);
</script>

{#snippet back()}
  <a class="page-back inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground pointer-coarse:min-h-11" href={href(resume ? `/campaigns/${id}` : '/drafts')}><ArrowLeft size={16} aria-hidden="true" />{resume ? 'Zurück zum Versand' : 'Entwürfe'}</a>
{/snippet}

{#snippet fromTemplate()}
  <PickTemplate paper />
{/snippet}

{#if fehler}
  <div class="mb-4">{@render back()}</div>
  <h1 class="mb-6">{resume ? 'Text ändern' : 'Entwurf'}</h1>
  <Ladefehler text={fehler} erneut={() => laden(true)} endgueltig={nichtDa} />
{:else if !neu && (!d || (d.versand.tags.length && mayChoose === null && !tagsFailed && bearbeitbar))}
  <div class="mb-4">{@render back()}</div>
  <h1 class="mb-6">{resume ? 'Text ändern' : 'Entwurf'}</h1>
  <div class="page-scroll page-columns page-wide"><Laden form="formular" /></div>
{:else if neu && !bearbeitbar}
  <div class="mb-4">{@render back()}</div>
  <h1 class="mb-6">Neuer Newsletter</h1>
  <Meldung art="warnung">Einen Newsletter schreiben darf eine Person mit dem Recht „Versand bearbeiten“.</Meldung>
{:else}
  <div class="draft-view" class:conflicted={resume && autosave.state === 'conflict'} class:has-bar={!!d && !tested} style:--release-bar="{barHeight}px">
    <header class="draft-head mb-3 flex flex-col gap-1">
      <div class="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1 text-sm">
        {@render back()}
        <span class="ml-auto"></span>
        {#if !neu && d && editable}
          <span class="flex items-center gap-1 {unsaved ? 'font-medium text-destructive' : 'text-muted-foreground'}" role="status" data-testid="save-state" title={saveText}>
            {#if autosave.state === 'saved' && !unstored && !unsaved}<Check size={15} aria-hidden="true" />{/if}{headStatus}
          </span>
        {:else if !neu && d && !editable}
          <span class="text-muted-foreground">Nur ansehen · angelegt {zeit(d.versand.angelegt)}</span>
        {/if}
        {#if !neu && d}
          <MoreMenu>
            {#if editable}
              <p class="m-0 px-3 py-1.5 text-xs text-muted-foreground" data-testid="saved-by">{saveText}</p>
              {#if !resume}
                <button type="button" disabled={editorSave.disabled} title="Diesen Stand als frühere Fassung festhalten (⌘S oder Strg+S)" onclick={editorSave.onsave}><BookmarkPlus size={16} aria-hidden="true" />{editorSave.label}</button>
                <SaveTemplate campaign={d.versand.id} suggestion={d.versand.betreff} disabled={pending} ondone={templateSaved} />
                {#if app.darf('superadmin')}<Assign type="campaign" ids={[d.versand.id]} what={`Entwurf „${d.versand.betreff}“`} ondone={() => geheZu('/drafts')} />{/if}
              {/if}
            {/if}
            <button type="button" onclick={() => (versionsOpen = true)}><History size={16} aria-hidden="true" />Frühere Fassungen</button>
            <ObjectHistory linkOnly type="campaign" id={d.versand.id} back={`/drafts/${d.versand.id}`} backLabel={resume ? 'zum Versand' : 'zum Entwurf'} />
            {#if editable}
              {#if !resume}<DeleteDrafts size="sm" choice={[{ id: d.versand.id, subject: d.versand.betreff }]} ondone={deleted} />{/if}
              <hr />
              {#each editor?.menuItems() ?? [] as item (item.label)}
                <button type="button" data-testid={item.testid} data-locked={item.locked ? 'true' : undefined} onclick={item.run}>{item.label}{#if item.hint}<span class="ml-auto text-xs text-muted-foreground">{item.hint}</span>{/if}</button>
              {/each}
            {/if}
          </MoreMenu>
        {:else if neu && editable}
          <span class="text-muted-foreground">Noch nicht angelegt</span>
          <MoreMenu>
            {#each editor?.menuItems() ?? [] as item (item.label)}
              <button type="button" data-testid={item.testid} data-locked={item.locked ? 'true' : undefined} onclick={item.run}>{item.label}{#if item.hint}<span class="ml-auto text-xs text-muted-foreground">{item.hint}</span>{/if}</button>
            {/each}
          </MoreMenu>
        {/if}
      </div>
      <h1 class="sr-only">{neu ? 'Neuer Newsletter' : betreff}</h1>
      {#if editable}
        <label for="betreff" class="sr-only">Betreff</label>
        <textarea id="betreff" rows="1" maxlength="255" placeholder="Worum geht es?" class="draft-subject w-full" value={betreff} oninput={(e) => (betreff = e.currentTarget.value.replace(/\n/g, ' '))} onkeydown={(e) => e.key === 'Enter' && e.preventDefault()} aria-invalid={feldFehler.betreff ? 'true' : undefined} aria-describedby={feldFehler.betreff ? 'betreff-fehler' : undefined}></textarea>
        {#if feldFehler.betreff}<p id="betreff-fehler" class="m-0 text-sm text-destructive" role="alert">{feldFehler.betreff}</p>{/if}
      {:else}
        <p class="m-0 text-2xl font-semibold break-words" aria-hidden="true">{betreff}</p>
      {/if}
      {#if resume && d}
        <p class="m-0 text-sm font-medium">{d.bericht.sent === 0 ? 'Noch hat niemand die Mail bekommen.' : `${people(d.bericht.sent)} ${d.bericht.sent === 1 ? 'hat' : 'haben'} die Mail schon.`} {d.bericht.pending === 1 ? 'Änderungen bekommt nur die eine noch offene Person.' : `Änderungen bekommen nur die ${zahl(d.bericht.pending)} noch offenen Empfänger.`}</p>
      {/if}
    </header>

    {#if note}<div class="mb-3"><Meldung art="ok">{note}</Meldung></div>{/if}
    {#if !editable && !neu}
      <div class="mb-3">
        <Meldung art="warnung">
          {#if locked}Dieser Entwurf geht nur an Personen {savedLabel}. Bearbeiten, testen und senden darf eine Person mit Rechten für alle Newsletter.
          {:else}Sie können diesen Entwurf ansehen. Ändern, testen und senden darf eine Person mit dem Recht „Versand bearbeiten“.{/if}
        </Meldung>
      </div>
    {/if}
    {#if autosave.state === 'failed' && !resume}
      <div class="mb-3">
        <Meldung>
          <strong>Ihre letzte Änderung ist noch nicht gespeichert:</strong> {failure} Die Änderung bleibt hier erhalten; das
          Speichern wird alle 10 Sekunden erneut versucht. Test-Mail und Senden gehen erst wieder, wenn gespeichert ist.
          <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline underline-offset-4" onclick={() => void autosave.run()}>Jetzt erneut speichern</button>
        </Meldung>
      </div>
    {:else if autosave.state === 'conflict'}
      <div class="mb-3" bind:this={conflictBox}>
        <Meldung>
          <strong>{conflict?.by ?? 'Jemand'} hat diesen {resume ? 'Versand' : 'Entwurf'} inzwischen geändert{conflict ? ` (${ago(conflict.at)})` : ''}.</strong>
          Ihre Änderung ist nicht gespeichert.
          <span class="mt-2 flex flex-wrap gap-2">
            <Button type="button" variant="outline" size="sm" class="pointer-coarse:min-h-11" onclick={reload}>Neu laden</Button>
            <Button type="button" variant="outline" size="sm" class="pointer-coarse:min-h-11" onclick={keepMine}>Meine Fassung behalten</Button>
          </span>
        </Meldung>
      </div>
    {:else if autosave.state === 'invalid'}
      <div class="mb-3"><Meldung art="warnung">Noch nicht gespeichert. Bitte das markierte Feld berichtigen.</Meldung></div>
    {/if}
    {#if message && (neu || !editable)}<div class="mb-3"><Meldung art={message.art}>{message.text}</Meldung></div>{/if}

    <div class="draft-grid page-scroll page-columns page-wide grid content-start gap-4 xl:items-start {editable && !neu ? 'xl:grid-cols-[minmax(0,1fr)_20rem]' : ''}">
      <!-- "Text ändern" for pasted HTML; the mail editor brings its own for a mail from blocks. -->
      {#snippet textEdit(width: 'phone' | 'desktop')}
        <TextEdit {html} {text} {width} marks={footerMarks} onshowtext={showPlain} onchange={(h, t) => ((html = h), (text = t))} />
      {/snippet}
      {#snippet preview()}
        {#if neu || d}
          <Vorschau id={neu ? null : Number(id)} {betreff} {text} {html} tags={editable && mayChoose ? picked : undefined} mailserverId={d?.versand.mailserver?.id ?? null} fussnote={editable ? undefined : 'Mailprogramme stellen manches anders dar. Der Link am Ende ist in der Vorschau nur ein Platzhalter.'} />
        {/if}
      {/snippet}
      {#snippet plain()}
        <TextVersion bind:text bind:textManual auto={!!blocks} behind={blocksIncomplete} error={feldFehler.text ?? null} title="Fassung ohne Gestaltung" marks={footerMarks} note={footerMarks.slice(0, 2).some((m) => text.includes(m.code)) ? 'Für Mailprogramme ohne HTML. An der Stelle des Platzhalters steht beim Senden der persönliche Abmeldelink.' : undefined} />
      {/snippet}
      {#snippet recipients()}
        <DraftRecipients bind:picked {choices} {mayChoose} failed={tagsFailed} retry={loadTags} saved={savedTags} savedSentence={savedLabel} savedCount={d ? (resume ? d.bericht.pending : d.empfaenger_bei_freigabe) : null} savedExcluded={d && !resume ? d.excluded : []} beforeList={() => autosave.flush()} changed={audienceChanged} editable={!resume} isNew={neu} draftId={neu ? null : id} {busy} />
      {/snippet}
      {#if editable}
        <!-- Focus coming back from a dialog may scroll the column sideways by a few pixels; it never should. -->
        <div class="draft-edit flex min-w-0 flex-col gap-3 {neu ? 'mx-auto w-full max-w-[880px]' : ''}" onscroll={(e) => { if (e.currentTarget.scrollLeft) e.currentTarget.scrollLeft = 0; }}>
          <MailEditor bind:this={editor} bind:blocks bind:html bind:text bind:textManual bind:incomplete={blocksIncomplete} bind:unstored bind:blockOpen footerOf={neu ? null : Number(id)} compact toolbarSave={resume} settingsTarget={wide.current && !neu ? blockSlot : null} intro={neu ? 'Womit möchten Sie beginnen?' : null} startPrimary={neu && !hasContent} emptyExtra={neu ? fromTemplate : undefined} {preview} save={editorSave} onhistory={neu ? undefined : () => (versionsOpen = true)} textEdit={!blocks && html.trim() ? textEdit : undefined} htmlError={feldFehler.html ?? null} footerNote={allIds(picked).length ? 'Die Links zum Beenden und Abmelden kommen beim Senden automatisch dazu.' : 'Die Fußzeile mit dem Abmeldelink kommt beim Senden automatisch dazu.'} emptyNote={textOnly ? 'Diese Mail geht bisher als reiner Text hinaus (unter „Erweitert“). Mit Bausteinen oder HTML bekommt sie eine Gestaltung.' : null} />
          {#if feldFehler.blocks}<Meldung>{feldFehler.blocks}</Meldung>{/if}
          {#if neu}
            <div class="draft-new-foot flex flex-col gap-3">
              <div class="rounded-xl border p-4">{@render recipients()}</div>
              <button type="button" class="flex cursor-pointer items-center gap-1.5 self-start border-0 bg-transparent p-0 text-sm underline underline-offset-4 pointer-coarse:min-h-11" aria-expanded={advanced} onclick={() => (advancedOpen = !advanced)}>Erweitert: Fassung ohne Gestaltung<ChevronDown size={16} class={advanced ? 'rotate-180' : ''} aria-hidden="true" /></button>
              {#if advanced}{@render plain()}{/if}
              <Button type="button" variant={hasContent ? 'default' : 'outline'} class="h-11 self-stretch sm:self-end" disabled={busy || mayChoose === null} onclick={() => void submit()}>Entwurf anlegen</Button>
              <p class="m-0 text-sm text-muted-foreground sm:text-right">Test-Mail und Senden kommen, sobald der Entwurf angelegt ist.</p>
            </div>
          {/if}
        </div>
      {:else}
        <div class="min-w-0">{@render preview()}</div>
      {/if}
      {#if editable && !neu}
        <!-- The settings of the chosen block take the place of "Versand". -->
        <div class="draft-block min-w-0 {blockOpen && wide.current ? '' : 'hidden'}" bind:this={blockSlot}></div>
        <section class="draft-send flex min-w-0 flex-col rounded-xl border {tested ? 'tested' : ''} {blockOpen && wide.current ? 'hidden' : ''}" aria-label="Versand">
          <ColumnCue target={settings} up watch={spamBox} label={spamVerdict ? `Spam-Einschätzung oben: ${spamVerdict}` : 'Spam-Einschätzung oben'} />
          <div class="draft-send-settings flex flex-col gap-3 p-4" bind:this={settings}>
            {@render recipients()}
            {#if d && !resume}
              {#if d.versand.mailserver}
                <p class="m-0 text-sm break-words text-muted-foreground">Von: {d.versand.mailserver.absender_name} &lt;{d.versand.mailserver.absender_adresse}&gt;</p>
              {:else}
                <Meldung art="warnung">Es ist noch kein Mailserver eingerichtet. Ohne ihn geht keine Test-Mail hinaus.</Meldung>
              {/if}
            {/if}
            {#if d}
              <!-- A new stored state is assessed anew. -->
              <div class="draft-spam border-t pt-3" bind:this={spamBox}>
                {#key JSON.stringify([d.versand.betreff, d.versand.text, d.versand.html, d.versand.mailserver?.absender_adresse])}
                  <SpamCheck {id} {unsaved} bind:verdict={spamVerdict} />
                {/key}
              </div>
            {/if}
            <div class="flex flex-col gap-3 border-t pt-2">
              <button type="button" class="flex cursor-pointer items-center justify-between gap-2 border-0 bg-transparent p-0 py-1 text-left text-sm underline underline-offset-4 pointer-coarse:min-h-11" aria-expanded={advanced} onclick={() => (advancedOpen = !advanced)}>
                Erweitert: Fassung ohne Gestaltung{d?.versand.mailserver ? ', Mailserver' : ''}<ChevronDown size={16} class="shrink-0 {advanced ? 'rotate-180' : ''}" aria-hidden="true" />
              </button>
              {#if advanced}
                {@render plain()}
                <!-- The server is chosen once per newsletter on the page „Mailserver“ (card 9BF35111). -->
                {#if d?.versand.mailserver}<p class="m-0 text-sm break-words text-muted-foreground">Gesendet über „{d.versand.mailserver.bezeichnung}“</p>{/if}
              {/if}
            </div>
          </div>
          <ColumnCue target={settings} />
          {#if d}
            {#if resume && !d.bericht.release_pending && !dirty()}
              <p class="draft-release m-0 border-t p-4 text-sm text-muted-foreground">Noch nichts geändert. Ohne Änderung läuft der Versand auf seiner Seite mit „Fortsetzen“ weiter.</p>
            {:else}
              <DraftRelease bind:barHeight {resume} {tested} voided={voidedByChange && !resume} blocked={unsaved || !!unstored} refusedText={unstored === 'failed'} {busy} {message} bind:codeError {senderWarning} {after} label={releaseLabel} {nobody} bind:code bind:sendTime ontest={test} onrelease={release} />
            {/if}
          {/if}
        </section>
      {/if}
    </div>
  </div>
{/if}

{#if !neu && d}
  <DraftVersions bind:open={versionsOpen} draft={Number(id)} current={{ subject: betreff, text, html }} {editable} before={async () => (resume ? !dirty() || (await save()) === 'saved' : await autosave.flush())} onrestored={() => laden(true)} />
{/if}
