<script lang="ts">
  // HTML of the sign-up forms (card 656D40E8): the template of the newsletter, or the own HTML of one form. The draft
  // saves by itself and reaches the websites only with „Veröffentlichen“. The preview is built by the server and runs
  // in a frame without scripts. API: docs/form-templates.md.
  import { onDestroy, onMount, untrack, tick } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import * as Dialog from '$lib/components/ui/dialog';
  import { adminRequest as request, hasPermission, href, readAfter, zeit } from './api.svelte';
  import { Autosave, type SaveResult } from './draft-autosave.svelte';
  import { askBeforeLeaving } from './leave-guard';
  import { segmented } from './segmented';
  import LoadError from './Ladefehler.svelte';
  import Alert from './Meldung.svelte';
  import { SWITCH, effectSummary, ownSummary, publishQuestion, type FormEffect } from './form-template';

  type Problem = { line: number | null; text: string };
  type Look = { page_url: string; host: string; missing: string[] };
  type State = {
    form: FormEffect | null;
    html: string;
    has_draft: boolean;
    draft_saved_at: string | null;
    draft_saved_by: string | null;
    published: boolean;
    own_in_use: boolean;
    revision: string;
    problems: Problem[];
    versions: { id: number; published_at: string | null; published_by: string | null }[];
    forms: FormEffect[];
    look: Look | null;
    hosts: string[];
  };
  type Refusal = { field?: string; conflict?: boolean; problems?: Problem[] };
  type PreviewState = 'empty' | 'error' | 'sent';
  type Prompt = 'publish' | 'discard' | 'newsletter' | 'versions' | 'live' | null;

  let {
    target,
    name = '',
    onclose,
    onchanged,
    oncode,
  }: {
    /** `newsletter` or the number of a form. */
    target: 'newsletter' | number;
    name?: string;
    onclose: (notice?: string) => void;
    /** Something reached the websites or changed which HTML a form uses. */
    onchanged: () => unknown;
    /** Shows the embed code of a form in place of this dialog; missing where that would drop what was typed. */
    oncode?: (form: number) => void;
  } = $props();

  const canEdit = hasPermission('forms.edit_html');
  const isForm = $derived(target !== 'newsletter');
  const address = $derived(`form-templates/${target}`);

  let data = $state<State | null>(null);
  let loadFailed = $state(false);
  let html = $state('');
  let saved = $state('');
  let prompt = $state<Prompt>(null);
  let busy = $state(false);
  let actionError = $state('');
  let saveError = $state('');
  let notice = $state('');

  const dirty = () => canEdit && !!data && html !== saved;

  /** The state the server answers with. The typed text stays: it may be ahead of this answer. */
  function apply(next: State) {
    data = next;
  }
  // A draft that was already there when the text was loaded may be someone else's.
  let found = $state(false);
  const waiting = $derived(
    found && data?.has_draft && data.draft_saved_by
      ? `Gespeicherter Entwurf von ${data.draft_saved_by}${data.draft_saved_at ? ` vom ${zeit(data.draft_saved_at)}` : ''}.`
      : '',
  );
  /** Shows the server's text, after loading and after every step that changes it there. */
  function show(next: State) {
    apply(next);
    html = next.html;
    saved = next.html;
    autosave.reset();
    saveError = '';
  }

  async function save(): Promise<SaveResult> {
    const sent = html;
    const r = await request<State & Refusal>('POST', address, { html: sent, revision: data!.revision });
    if (r.status === 200) {
      // Somebody stored right after this: their text must not count as the one on screen.
      if (r.data.html !== sent) {
        saveError = '';
        return 'conflict';
      }
      apply(r.data);
      found = false;
      saved = sent;
      saveError = '';
      // The connection is back: the message at the preview is over too.
      if (previewError) void preview();
      return 'saved';
    }
    saveError = r.error ?? '';
    if (r.status === 409 && r.data.conflict) return 'conflict';
    return r.status === 422 ? 'invalid' : 'failed';
  }
  const autosave = new Autosave(dirty, save);

  async function load() {
    loadFailed = false;
    const r = await request<State>('GET', address);
    if (r.status !== 200) {
      loadFailed = !r.cancelled;
      return;
    }
    show(r.data);
    found = r.data.has_draft;
    // Nothing loads by itself: the only registered website is just typed in already.
    lookUrl = r.data.look?.page_url ?? (r.data.hosts.length === 1 ? `https://${r.data.hosts[0]}/` : '');
    // Shown first: a form that takes its fields from here, on the website or about to.
    if (!isForm) previewForm = (['changes', 'not_embedded'].flatMap((e) => r.data.forms.filter((f) => f.effect === e))[0] ?? r.data.forms[0])?.id ?? null;
  }

  askBeforeLeaving(dirty);
  onMount(() => void load());
  onDestroy(() => {
    // Left by the browser's back button: what is typed is still stored.
    if (dirty() && autosave.state !== 'conflict') readAfter(autosave.run().finally(() => autosave.reset())); // no retry for a dialog that is gone
    else autosave.reset();
    clearTimeout(previewTimer);
  });

  function typed() {
    notice = '';
    actionError = '';
    autosave.changed();
  }

  async function close() {
    if (busy) return;
    if (dirty()) {
      busy = true;
      const stored = await autosave.flush();
      busy = false;
      if (!stored && !confirm('Ihre letzten Änderungen sind nicht gespeichert. Trotzdem schließen?')) return;
    }
    // Nothing is left to store, also where the person chose to drop it.
    saved = html;
    autosave.reset();
    onclose();
  }

  const conflict = $derived(autosave.state === 'conflict');
  const problems = $derived(data?.problems ?? []);
  const problemText = $derived(
    problems.map((p) => (p.line ? `${p.text.replace(/\.$/, '')} (Zeile ${p.line}).` : p.text)).join(' '),
  );
  const somethingToPublish = $derived(!!data && (data.has_draft || html !== saved || (isForm && data.published && !data.own_in_use)));
  const publishBlocked = $derived(busy || conflict || !somethingToPublish || problems.length > 0 || autosave.state === 'invalid');

  /** A step on the server: everything typed is stored first, so it acts on what is on screen. */
  async function step(path: string, body: Record<string, unknown> = {}): Promise<State | null> {
    busy = true;
    actionError = '';
    notice = '';
    const r = await request<State & Refusal>('POST', `${address}/${path}`, { ...body, revision: data!.revision });
    busy = false;
    if (r.status === 200) return r.data;
    if (r.data.conflict) {
      autosave.state = 'conflict';
      saveError = r.error ?? '';
    } else if (r.data.problems) {
      data!.problems = r.data.problems;
    } else if (!r.cancelled) {
      actionError = r.error ?? 'Bitte versuchen Sie es noch einmal.';
    }
    return null;
  }

  async function stored(): Promise<boolean> {
    busy = true;
    const ok = await autosave.flush();
    busy = false;
    return ok;
  }

  async function open(next: Prompt) {
    notice = '';
    actionError = '';
    if (next === 'publish' && (!(await stored()) || problems.length)) return;
    prompt = next;
  }

  // ------------------------------------------------------------------------------------ Draft on the real page
  let link = $state('');
  let linkPage = $state('');
  let linkError = $state('');
  let linkBusy = $state(false);
  let linkCopied = $state(false);
  const looked = $derived(data?.form ?? data?.forms.find((f) => f.id === previewForm) ?? null);
  /** Why the chosen form cannot show the draft on its page. */
  const liveBlock = $derived.by((): { title: string; text: string; code?: boolean } | null => {
    if (!data) return null;
    if (!looked) return { title: 'Noch kein Formular.', text: 'Legen Sie zuerst ein Formular an und fügen Sie seinen Code auf Ihrer Seite ein.' };
    const other = isForm ? '' : ' Oder wählen Sie unten ein anderes Formular.';
    if (!isForm && looked.effect === 'own_template') return { title: `„${looked.name}“ hat eine eigene Vorlage.`, text: 'Dieser Entwurf kommt dort nicht an. Wählen Sie unten ein anderes Formular.' };
    if (looked.effect === 'on_website') return { title: `„${looked.name}“ geht erst mit dem neuen Code.`, text: `Die Felder stehen fest auf Ihrer Seite. ${SWITCH}${other}` };
    if (!looked.embedded) return { title: `„${looked.name}“ geht erst mit dem neuen Code.`, text: `Auf Ihrer Seite steht noch der alte, er kann keinen Entwurf zeigen. Fügen Sie den neuen Code einmal ein und öffnen Sie die Seite.${other}`, code: true };
    if (!data.has_draft) return { title: 'Es gibt keinen Entwurf.', text: 'Ihre Seite zeigt schon die veröffentlichte Fassung.' };
    if (problems.length) return { title: 'Der Entwurf hat noch Fehler.', text: 'Beheben Sie sie zuerst, dann lässt er sich auf Ihrer Seite ansehen.' };
    return null;
  });

  async function openLive() {
    notice = '';
    actionError = '';
    link = '';
    linkError = '';
    linkCopied = false;
    if (canEdit && !(await stored())) return;
    prompt = 'live';
    linkPage = looked?.page ?? data!.look?.page_url ?? '';
    if (!liveBlock && linkPage) await createLink();
  }
  // Another form in the preview while the panel is open: the link belongs to that one.
  $effect(() => {
    void previewForm;
    if (untrack(() => prompt) === 'live') untrack(() => void openLive());
  });

  async function createLink() {
    linkBusy = true;
    linkError = '';
    const r = await request<{ url: string }>('POST', `${address}/preview-link`, { form: looked!.id, url: linkPage.trim() });
    linkBusy = false;
    if (r.status === 200) {
      link = r.data.url;
      looked!.page = linkPage.trim();
    } else if (!r.cancelled) {
      linkError = r.error ?? 'Bitte versuchen Sie es noch einmal.';
      await tick();
      document.getElementById('form-live-page')?.focus({ preventScroll: true });
    }
  }
  async function copyLink() {
    try {
      await navigator.clipboard.writeText(link);
      linkCopied = true;
    } catch {
      document.querySelector<HTMLInputElement>('#form-live-link')?.select();
    }
  }

  async function publish() {
    const next = await step('publish');
    prompt = null;
    if (!next) return;
    show(next);
    notice = 'Veröffentlicht.';
    await onchanged();
  }

  async function discard() {
    // Without a draft on the server only the text on screen is dropped.
    await stored();
    if (conflict) {
      prompt = null;
      return;
    }
    if (!data!.has_draft) {
      prompt = null;
      show(data!);
      return;
    }
    const next = await step('discard');
    prompt = null;
    if (!next) return;
    show(next);
    notice = 'Entwurf verworfen.';
  }

  async function useNewsletter() {
    if (!(await stored())) {
      prompt = null;
      return;
    }
    const next = await step('use-newsletter');
    prompt = null;
    if (!next) return;
    show(next);
    await onchanged();
    onclose(`„${next.form?.name ?? name}“ nutzt wieder die Vorlage.`);
  }

  async function restore(version: number) {
    if (!(await stored())) {
      prompt = null;
      return;
    }
    const next = await step('restore', { version });
    prompt = null;
    if (!next) return;
    show(next);
    notice = 'Als Entwurf wiederhergestellt. Auf der Website gilt er erst nach „Veröffentlichen“.';
  }

  async function loadNewState() {
    prompt = null;
    busy = true;
    actionError = '';
    const r = await request<State>('GET', address);
    busy = false;
    // Without an answer the typed text stays, and so does the offer.
    if (r.status === 200) show(r.data);
    else if (!r.cancelled) actionError = r.error ?? 'Der neue Stand ließ sich nicht laden. Bitte versuchen Sie es noch einmal.';
  }

  // ---------------------------------------------------------------------------------------------------- Preview
  let tab = $state<'html' | 'preview'>('html');
  let device = $state<'phone' | 'desktop'>(matchMedia('(max-width: 767px)').matches ? 'phone' : 'desktop');
  let previewState = $state<PreviewState>('empty');
  let previewForm = $state<number | null>(null);
  let previewError = $state('');
  let previewTimer: ReturnType<typeof setTimeout> | undefined;
  let asked = 0;
  // The old picture stays until the new one has loaded: two frames for that moment, told apart by their address.
  let shown = $state<string | null>(null);
  let next = $state<string | null>(null);
  let height = $state(320);
  let room = $state(0);
  const frames = $derived([shown, next].filter((u): u is string => !!u));
  const frameWidth = $derived(device === 'phone' ? Math.min(390, room || 390) : Math.max(760, room));
  const scale = $derived(room > 0 ? Math.min(1, room / frameWidth) : 1);

  async function preview() {
    const mine = ++asked;
    const path = isForm || previewForm === null ? address : `form-templates/${previewForm}`;
    const r = await request<{ url: string }>('POST', `${path}/preview`, { html, state: previewState });
    if (mine !== asked) return; // a newer request is on its way
    if (r.status === 200) {
      previewError = '';
      // The same page again has the same address: it is on screen already.
      next = r.data.url === shown ? null : r.data.url;
    } else if (!r.cancelled) {
      previewError = r.error ?? 'Die Vorschau lässt sich gerade nicht laden.';
    }
  }

  let lookVersion = $state(0);
  const previewOf = $derived(data ? JSON.stringify([html, previewState, previewForm, lookVersion]) : null);
  $effect(() => {
    if (previewOf === null) return;
    clearTimeout(previewTimer);
    previewTimer = setTimeout(() => void preview(), shown || next ? 400 : 0);
  });

  const frameElements: Record<string, HTMLIFrameElement> = {};
  /** The button that opened this is gone. Without a focus of its own the dialog would jump to the first field in here
   *  and push its title out of view. */
  let promptBox = $state<HTMLElement>();
  function arrive(node: HTMLElement) {
    node.focus({ preventScroll: true });
    node.closest('[data-slot=dialog-content]')?.scrollTo(0, 0);
  }
  // The same between the address and the link: each takes the place of the other, with the button that was pressed.
  $effect(() => {
    void link;
    if (promptBox && document.activeElement === document.body) arrive(promptBox);
  });
  function frame(node: HTMLIFrameElement, url: string) {
    frameElements[url] = node;
    return { destroy: () => void delete frameElements[url] };
  }
  /** The page comes from the program itself and runs no script, so its height can be read. */
  function measure() {
    const body = shown ? frameElements[shown]?.contentDocument?.body : null;
    if (body?.offsetHeight) height = Math.max(120, body.offsetHeight);
  }
  function loaded(url: string) {
    if (url === next) {
      shown = url;
      next = null;
    }
    measure();
  }
  $effect(() => {
    void [frameWidth, tab, shown];
    const id = requestAnimationFrame(measure);
    return () => cancelAnimationFrame(id);
  });

  // ------------------------------------------------------------------------------------------- Look of the website
  let lookUrl = $state('');
  let lookBusy = $state(false);
  let lookError = $state('');
  async function loadLook(event: SubmitEvent) {
    event.preventDefault();
    lookBusy = true;
    lookError = '';
    const r = await request<Look>('POST', 'form-look', { url: lookUrl.trim() });
    lookBusy = false;
    if (r.status === 200) {
      data!.look = r.data;
      lookVersion++;
    } else if (!r.cancelled) {
      lookError = r.error ?? 'Bitte versuchen Sie es noch einmal.';
    }
  }

  /** Leaves for the code of the form that is looked at; what was typed is stored already. */
  function showCode() {
    const form = looked!.id;
    saved = html;
    autosave.reset();
    oncode!(form);
  }

  const title = $derived(isForm ? `Eigene Vorlage: „${data?.form?.name ?? name}“` : 'HTML-Vorlage für alle Formulare');
  const description = $derived.by(() => {
    if (!data) return '';
    if (data.form) return ownSummary(data.form.effect, data.own_in_use);
    return effectSummary(data.forms);
  });
  const question = $derived.by(() => {
    if (!data) return '';
    if (!data.form) return publishQuestion(data.forms);
    const live = data.form.effect === 'changes' || data.form.effect === 'own_template';
    const effect = live
      ? `Auf Ihrer Website ändert sich sofort: „${data.form.name}“.`
      : 'Auf Ihrer Website ändert sich noch nichts, solange dort nicht der neue Code mit den Feldern aus dem Newslettersystem steht.';
    return `${effect} Die bisherige Fassung können Sie unter „Vorherige Version“ wiederherstellen.`;
  });
  const chips = ['{{heading}}', '{{button_label}}', '{{consent_text}}', '{{privacy_url}}'];
  const select = 'field-select min-h-11 min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm lg:min-h-9 dark:bg-input/30';
  // Important: dialogs give buttons 40 px (verwaltung.css), too little for a finger.
  const action = 'max-lg:!min-h-11 lg:min-h-9';
</script>

<svelte:window ononline={() => previewError && void preview()} />

{#snippet websites(problem: string)}
  {#if problem.includes('„Schutz vor Bots“') && hasPermission('einstellungen.lesen')}
    <a class="whitespace-nowrap underline underline-offset-2" href={href('/bot-protection')}>„Schutz vor Bots“ öffnen</a>
  {/if}
{/snippet}

<Dialog.Root bind:open={() => true, (v) => { if (!v) void close(); }}>
  <Dialog.Content
    data-testid="form-template"
    class="flex max-h-[calc(100dvh-1rem)] flex-col overflow-y-auto sm:max-h-[calc(100dvh-2rem)] sm:max-w-[min(67rem,calc(100%-2rem))] max-lg:[&_[data-slot=dialog-close]]:size-11"
  >
    <Dialog.Header class="pr-10">
      <Dialog.Title class="wrap-anywhere">{title}</Dialog.Title>
      <Dialog.Description class="wrap-anywhere">{description || 'HTML Ihrer Anmeldeformulare'}</Dialog.Description>
    </Dialog.Header>

    {#if loadFailed}
      <LoadError message="Die Vorlage konnte nicht geladen werden. Auf Ihrer Website ändert sich dadurch nichts." retry={load} />
    {:else if !data}
      <p class="sr-only" role="status">Die Vorlage wird geladen …</p>
      <div class="grid gap-3 md:grid-cols-2" aria-hidden="true" data-testid="form-template-loading">
        <div class="h-64 animate-pulse rounded-lg bg-muted"></div>
        <div class="h-64 animate-pulse rounded-lg bg-muted max-md:hidden"></div>
      </div>
    {:else}
      {#if conflict}
        <Alert art="warnung">
          <p class="m-0">{saveError || 'Jemand anderes hat die Vorlage inzwischen geändert.'} Wenn Sie den neuen Stand laden, geht Ihr Text verloren.</p>
          <Button variant="outline" class="mt-2 {action}" onclick={loadNewState}>Neuen Stand laden</Button>
        </Alert>
      {/if}

      {#if prompt}
        <!-- A question stands at the top and takes the place of the other buttons. -->
        <div class="rounded-lg border bg-card p-3 outline-none" role="group" tabindex="-1" bind:this={promptBox} use:arrive aria-labelledby="form-template-question" data-testid="form-template-prompt">
          {#if prompt === 'versions'}
            <h3 id="form-template-question" class="m-0 text-sm font-semibold">Vorherige Versionen</h3>
            {#if !data.versions.length}
              <p class="mt-2 mb-0 text-sm text-muted-foreground">Es gibt noch keine vorherige Version. Sie entsteht mit dem nächsten Veröffentlichen.</p>
            {:else}
              {#if data.has_draft && canEdit}<p class="mt-1 mb-0 text-xs text-muted-foreground">Ihr jetziger Entwurf wird beim Wiederherstellen ersetzt.</p>{/if}
              <ul class="m-0 mt-1 max-h-64 list-none divide-y overflow-y-auto p-0">
                {#each data.versions as version (version.id)}
                  <li class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 py-2">
                    <span class="min-w-0 text-sm wrap-anywhere">
                      {version.published_at
                        ? `Veröffentlicht am ${zeit(version.published_at)}${version.published_by ? ` von ${version.published_by}` : ''}`
                        : 'Mitgelieferte Vorlage'}
                    </span>
                    {#if canEdit}
                      <Button variant="outline" class={action} disabled={busy || conflict} onclick={() => restore(version.id)}>Als Entwurf wiederherstellen</Button>
                    {/if}
                  </li>
                {/each}
              </ul>
            {/if}
            <Button variant="outline" class="mt-2 {action}" onclick={() => (prompt = null)}>Zurück</Button>
          {:else if prompt === 'live'}
            <p id="form-template-question" class="m-0 text-sm wrap-anywhere">
              {#if liveBlock}
                <strong>{liveBlock.title}</strong> {liveBlock.text}{liveBlock.code && !oncode ? ' Sie finden ihn in der Liste der Formulare unter „Code anzeigen“.' : ''}
              {:else}
                <strong>Auf Ihrer Seite ansehen.</strong> Der Link zeigt den Entwurf nur dem, der ihn öffnet, und gilt 1&nbsp;Stunde. Besucher sehen weiter die veröffentlichte Fassung.
              {/if}
            </p>
            {#if liveBlock}
              <div class="mt-3 flex flex-wrap gap-2">
                {#if liveBlock.code && oncode}<Button class={action} onclick={showCode}>Code anzeigen</Button>{/if}
                <Button variant="ghost" class={action} onclick={() => (prompt = null)}>Zurück</Button>
              </div>
            {:else if link}
              <Input id="form-live-link" class="mt-3 min-h-11 font-mono text-xs lg:min-h-9" readonly value={link} aria-label="Link zur Vorschau auf Ihrer Seite" onfocus={(e) => e.currentTarget.select()} />
              <p class="mt-2 mb-0 text-xs text-muted-foreground">Steht oben auf der Seite kein Hinweis „Entwurf“? Dann ist dieses Formular dort nicht mit dem neuen Code eingebaut.</p>
              <div class="mt-3 flex flex-wrap gap-2">
                <Button class={action} href={link} target="_blank" rel="noopener noreferrer">Seite öffnen</Button>
                <Button variant="outline" class={action} onclick={copyLink}>{linkCopied ? 'Kopiert' : 'Link kopieren'}</Button>
                <Button variant="ghost" class={action} onclick={() => (link = '')}>Andere Seite</Button>
                <Button variant="ghost" class={action} onclick={() => (prompt = null)}>Zurück</Button>
              </div>
            {:else}
              <form class="mt-3 flex flex-col gap-1" onsubmit={(event) => { event.preventDefault(); void createLink(); }}>
                <label class="text-xs text-muted-foreground" for="form-live-page">Adresse der Seite, auf der „{looked?.name}“ steht</label>
                <Input
                  id="form-live-page"
                  class="min-h-11 lg:min-h-9"
                  inputmode="url"
                  autocomplete="off"
                  spellcheck={false}
                  placeholder={data.hosts[0] ? `https://${data.hosts[0]}/` : 'https://www.ihre-praxis.de/'}
                  bind:value={linkPage}
                  aria-invalid={linkError ? 'true' : undefined}
                  aria-describedby={linkError ? 'form-live-error' : undefined}
                />
                {#if linkError}<p id="form-live-error" class="m-0 text-sm text-destructive wrap-anywhere" role="alert">{linkError} {@render websites(linkError)}</p>{/if}
                <div class="mt-2 flex flex-wrap gap-2">
                  <Button type="submit" class={action} disabled={linkBusy || !linkPage.trim()}>{linkBusy ? 'Wird erstellt …' : 'Link erstellen'}</Button>
                  <Button type="button" variant="ghost" class={action} onclick={() => (prompt = null)}>Zurück</Button>
                </div>
              </form>
            {/if}
          {:else}
            <p id="form-template-question" class="m-0 text-sm wrap-anywhere">
              {#if prompt === 'publish'}
                <strong>Jetzt veröffentlichen?</strong> {question}
              {:else if prompt === 'discard'}
                <strong>Entwurf verwerfen?</strong> Ihr geändertes HTML wird gelöscht. Die veröffentlichte Fassung bleibt.
              {:else}
                <strong>Wieder die Vorlage verwenden?</strong> Das Formular sieht dann aus wie die anderen. Ihr eigenes HTML bleibt gespeichert: Wählen Sie wieder „Eigene Vorlage“, ist es da.
              {/if}
            </p>
            <div class="mt-3 flex flex-wrap gap-2">
              {#if prompt === 'publish'}
                <Button class={action} disabled={busy} onclick={publish}>{busy ? 'Wird veröffentlicht …' : 'Jetzt veröffentlichen'}</Button>
              {:else if prompt === 'discard'}
                <Button variant="destructive" class={action} disabled={busy} onclick={discard}>Entwurf verwerfen</Button>
              {:else}
                <Button class={action} disabled={busy} onclick={useNewsletter}>Vorlage verwenden</Button>
              {/if}
              <Button variant="outline" class={action} disabled={busy} onclick={() => (prompt = null)}>{prompt === 'discard' ? 'Behalten' : 'Abbrechen'}</Button>
            </div>
          {/if}
        </div>
      {/if}
      {#if actionError}<Alert>{actionError}</Alert>{/if}
      {#if notice}<p class="m-0 text-sm font-medium" role="status">{notice}</p>{/if}

      <div class="segmented self-center md:hidden" use:segmented role="group" aria-label="Ansicht">
        <button type="button" class="!min-h-11" aria-pressed={tab === 'html'} onclick={() => (tab = 'html')}>HTML</button>
        <button type="button" class="!min-h-11" aria-pressed={tab === 'preview'} onclick={() => (tab = 'preview')}>Vorschau</button>
      </div>

      <div class="grid items-start gap-4 md:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
        <div class="flex min-w-0 flex-col gap-2 {tab === 'html' ? '' : 'max-md:hidden'}">
          <label class="text-sm font-medium" for="form-template-html">Ihr HTML</label>
          <Textarea
            id="form-template-html"
            class="h-72 resize-y font-mono [field-sizing:fixed] md:h-80 md:text-[13px]"
            spellcheck={false}
            autocapitalize="off"
            autocomplete="off"
            readonly={!canEdit || !!prompt || busy}
            bind:value={html}
            oninput={typed}
            aria-invalid={problems.length || autosave.state === 'invalid' ? 'true' : undefined}
            aria-describedby={problems.length ? 'form-template-problems form-template-help' : 'form-template-help'}
          />
          {#if autosave.state === 'invalid'}
            <Alert>{saveError || 'So lässt sich das HTML nicht speichern.'}</Alert>
          {:else if problems.length}
            <div id="form-template-problems" data-testid="form-template-problems">
              <Alert><strong>Nicht veröffentlichbar:</strong> {problemText}</Alert>
            </div>
          {/if}
          {#if !canEdit}
            <p class="m-0 text-sm">Sie können die Vorlage ansehen. Ändern darf, wer das Recht „Formular-HTML bearbeiten“ hat.</p>
          {/if}
          <p id="form-template-help" class="m-0 text-xs text-muted-foreground">
            Platzhalter, je Formular verschieden:
            {#each chips as chip, i (chip)}<code class="font-mono">{chip}</code>{i < chips.length - 1 ? ', ' : '. '}{/each}
            Die <code class="font-mono">nl-</code>Klassen gestaltet das CSS Ihrer Website. Keine Skripte.
          </p>
        </div>

        <div class="flex min-w-0 flex-col gap-2 {tab === 'preview' ? '' : 'max-md:hidden'}" role="group" aria-label="Vorschau">
          <div class="flex flex-wrap items-center gap-x-4 gap-y-2">
            {#if data.form || data.forms.length}
              <label class="flex min-w-0 max-w-full items-center gap-2 text-xs text-muted-foreground">
                Formular
                <select class="{select} max-w-[16rem] text-foreground" bind:value={previewForm} disabled={!!data.form}>
                  {#if data.form}
                    <option value={null}>{data.form.name}</option>
                  {:else}
                    {#each data.forms as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
                  {/if}
                </select>
              </label>
            {/if}
            <div class="flex items-center gap-2 text-xs text-muted-foreground">
              <span aria-hidden="true">Gerät</span>
              <div class="segmented" use:segmented role="group" aria-label="Gerät">
                <button type="button" class="max-lg:!min-h-11" aria-pressed={device === 'phone'} onclick={() => (device = 'phone')}>Handy</button>
                <button type="button" class="max-lg:!min-h-11" aria-pressed={device === 'desktop'} onclick={() => (device = 'desktop')}>Rechner</button>
              </div>
            </div>
            <div class="flex items-center gap-2 text-xs text-muted-foreground">
              <span aria-hidden="true">Zustand</span>
              <div class="segmented" use:segmented role="group" aria-label="Zustand">
                <button type="button" class="max-lg:!min-h-11" aria-pressed={previewState === 'empty'} onclick={() => (previewState = 'empty')}>Leer</button>
                <button type="button" class="max-lg:!min-h-11" aria-pressed={previewState === 'error'} onclick={() => (previewState = 'error')}>Fehler</button>
                <button type="button" class="max-lg:!min-h-11" aria-pressed={previewState === 'sent'} onclick={() => (previewState = 'sent')}>Gesendet</button>
              </div>
            </div>
          </div>

          {#if canEdit}
            <form class="flex flex-col gap-1" onsubmit={loadLook}>
              <label class="text-xs text-muted-foreground" for="form-look-url">Aussehen Ihrer Website: Adresse der Seite</label>
              <div class="flex flex-wrap gap-2">
                <Input
                  id="form-look-url"
                  class="min-h-11 min-w-0 flex-1 basis-56 lg:min-h-9"
                  inputmode="url"
                  list="form-look-hosts"
                  autocomplete="off"
                  spellcheck={false}
                  placeholder={data.hosts.length > 1 ? 'Wählen oder eintippen' : 'https://www.ihre-praxis.de/'}
                  bind:value={lookUrl}
                  aria-invalid={lookError ? 'true' : undefined}
                  aria-describedby={lookError ? 'form-look-error' : 'form-look-status'}
                />
                <datalist id="form-look-hosts">
                  {#each data.hosts as host (host)}<option value="https://{host}/"></option>{/each}
                </datalist>
                <Button type="submit" variant="outline" class={action} disabled={lookBusy || !lookUrl.trim()}>{lookBusy ? 'Wird geladen …' : 'Aussehen laden'}</Button>
              </div>
            </form>
          {/if}
          {#if lookError}
            <div id="form-look-error" data-testid="form-look-error">
              <Alert art="warnung">
                Das Aussehen Ihrer Website ließ sich nicht laden. {lookError}
                {data.look ? `Die Vorschau zeigt weiter das Aussehen von ${data.look.host}.` : 'Die Vorschau zeigt das Formular ohne Gestaltung und sieht auf Ihrer Seite anders aus.'}
                {@render websites(lookError)}
              </Alert>
            </div>
          {/if}
          <div id="form-look-status" data-testid="form-look-status">
            {#if data.look}
              <p class="m-0 text-xs text-muted-foreground wrap-anywhere">Gestaltet mit dem CSS von {data.look.host}.{data.look.missing.length ? ` Nicht geladen und deshalb nicht zu sehen: ${data.look.missing.join(', ')}.` : ''}</p>
            {:else if !lookError}
              <Alert art="warnung">Ohne das Aussehen Ihrer Website. {!canEdit ? 'Das Formular sieht dort anders aus.' : `${lookUrl.trim() ? 'Laden Sie es mit „Aussehen laden“' : 'Tragen Sie die Adresse einer Ihrer erlaubten Seiten ein'}, sonst sieht das Formular dort anders aus.`}</Alert>
            {/if}
          </div>

          {#if previewError}
            <Alert>
              <p class="m-0">{previewError}</p>
              <Button variant="outline" class="mt-2 text-foreground {action}" onclick={() => void preview()}>Erneut versuchen</Button>
            </Alert>
          {/if}
          <div class="preview-frame rounded-lg border bg-muted/40 p-2" data-testid="form-template-preview" aria-busy={!!next}>
            <div class="[contain:inline-size]" bind:clientWidth={room}>
              <div class="relative mx-auto overflow-hidden" style:width="{frameWidth * scale}px" style:height="{height * scale}px">
                {#each frames as url (url)}
                  <iframe
                    title={url === shown ? 'Vorschau des Formulars' : 'Neue Vorschau wird geladen'}
                    src={url}
                    sandbox="allow-same-origin"
                    referrerpolicy="no-referrer"
                    inert={url !== shown}
                    class="absolute top-0 left-0 block origin-top-left border-0 bg-white {url === shown ? '' : 'invisible'}"
                    use:frame={url}
                    onload={() => loaded(url)}
                    style:width="{frameWidth}px"
                    style:height="{height}px"
                    style:transform={scale < 1 ? `scale(${scale})` : undefined}
                  ></iframe>
                {/each}
              </div>
            </div>
          </div>
          <p class="m-0 text-xs text-muted-foreground">Die Vorschau verschickt nichts, trägt niemanden ein und zählt nicht in der Statistik.</p>
        </div>
      </div>

      {#if canEdit}
        <p class="m-0 text-xs text-muted-foreground" role="status" data-testid="form-template-saving">
          {#if autosave.state === 'saving' || autosave.state === 'pending'}
            Entwurf wird gespeichert …
          {:else if autosave.state === 'failed'}
            <span class="text-destructive">{saveError || 'Der Entwurf ließ sich nicht speichern.'} Ihr Text bleibt hier stehen.</span>
            <Button variant="outline" class="ml-2 {action}" onclick={() => void autosave.run()}>Erneut speichern</Button>
          {:else if data.has_draft}
            {waiting || 'Entwurf automatisch gespeichert.'} Auf der Website gilt er erst nach „Veröffentlichen“.
          {:else}
            Änderungen werden automatisch als Entwurf gespeichert.
          {/if}
        </p>
      {/if}
    {/if}

    {#if !prompt}
      <!-- Stays in view while the rest scrolls; on a phone the stacked buttons would cover the text. -->
      <Dialog.Footer class="sm:sticky sm:-bottom-4 sm:z-10 sm:justify-between sm:bg-popover">
        <div class="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
          {#if data}
            <Button variant="ghost" class={action} onclick={() => open('versions')}>Vorherige Version</Button>
            {#if canEdit}
              {#if isForm && data.own_in_use}
                <Button variant="ghost" class={action} disabled={busy || conflict} onclick={() => open('newsletter')}>Wieder die Vorlage verwenden</Button>
              {/if}
              <Button variant="ghost" class={action} disabled={busy || conflict || (!data.has_draft && html === saved)} onclick={() => open('discard')}>Entwurf verwerfen</Button>
            {/if}
          {/if}
        </div>
        <div class="flex flex-col-reverse gap-2 sm:flex-row">
          <Button variant="outline" class={action} disabled={busy} onclick={close}>Schließen</Button>
          {#if data}
            <Button variant="outline" class={action} disabled={busy || conflict} onclick={() => void openLive()}>Auf der echten Seite ansehen</Button>
          {/if}
          {#if data && canEdit}
            <Button class={action} disabled={publishBlocked} onclick={() => open('publish')}>Veröffentlichen</Button>
          {/if}
        </div>
      </Dialog.Footer>
    {/if}
  </Dialog.Content>
</Dialog.Root>
