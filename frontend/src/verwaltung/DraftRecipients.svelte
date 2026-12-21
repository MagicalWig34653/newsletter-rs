<script lang="ts">
  // "Empfänger" in the column "Versand": how many get the mail and why, and the choice by tag.
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, zahl } from './api.svelte';
  import { withTags, type AudienceCount, type AudienceTag, type Excluded, type TagChoice, type TagMatch } from './audience';
  import Laden from './Laden.svelte';
  import Ladefehler from './Ladefehler.svelte';


  let {
    picked = $bindable(),
    match = $bindable(),
    choices,
    // Null until the list has loaded: unknown is not the same as "not allowed".
    mayChoose,
    failed,
    retry,
    saved,
    savedCount,
    savedExcluded,
    beforeList,
    changed,
    editable,
    isNew,
    draftId,
    busy,
  }: {
    picked: number[];
    match: TagMatch;
    choices: TagChoice[];
    mayChoose: boolean | null;
    failed: boolean;
    retry: () => void;
    saved: AudienceTag[];
    /** Recipients of the saved audience; null before the draft exists. */
    savedCount: number | null;
    /** Who of the saved audience is left out, with the reasons. */
    savedExcluded: Excluded[];
    /** Stores what was typed before the list opens; false if that did not work. */
    beforeList: () => Promise<boolean>;
    /** The choice differs from the saved one. */
    changed: boolean;
    /** False for a paused send: its recipients stay. */
    editable: boolean;
    isNew: boolean;
    /** The saved draft; its own recipients decide who counts as left out. */
    draftId: string | null;
    busy: boolean;
  } = $props();

  // Numbers for the current (possibly unsaved) selection.
  let selection = $state<AudienceCount | null>(null);
  let countFailed = $state(false);
  let recount = $state(0);
  let opened = $state(false);
  let showExcluded = $state(false);

  $effect(() => {
    void recount;
    const query = picked.length && mayChoose ? `ids=${picked.join(',')}&match=${match}${draftId === null ? '' : `&versand=${draftId}`}` : '';
    selection = null;
    countFailed = false;
    if (!query) return;
    let current = true;
    void anfrage<{ selection: AudienceCount }>('GET', `versaende/tags?${query}`).then((r) => {
      if (!current) return;
      if (r.status === 200) selection = r.daten.selection;
      else countFailed = true;
    });
    return () => (current = false);
  });

  function toggle(tag: number, on: boolean) {
    picked = on ? [...picked, tag] : picked.filter((t) => t !== tag);
  }

  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);
  // Chosen tags in the order of the list, a deleted one last: the words then match the server's.
  const pickedTags = $derived<AudienceTag[]>([
    ...choices.filter((t) => picked.includes(t.id)),
    ...picked.filter((id) => !choices.some((t) => t.id === id)).map((id) => ({ id, name: null })),
  ]);
  const gone = $derived(mayChoose ? pickedTags.filter((t) => t.name === null) : []);
  const offered = $derived(editable && !!mayChoose && (choices.length > 0 || picked.length > 0));
  // A new draft chooses first; a deleted tag has to be fixed, so the choice is open for it too.
  const open = $derived(offered && (isNew || opened || gone.length > 0));
  const count = $derived(changed ? (picked.length ? (selection?.recipients ?? null) : null) : savedCount);
  const excluded = $derived<Excluded[]>(changed ? (picked.length ? (selection?.excluded ?? []) : []) : savedExcluded);
  const excludedTotal = $derived(excluded.reduce((n, e) => n + e.count, 0));
  const canList = $derived(app.darf('kontakte.lesen'));
  let listBusy = $state(false);
  // The list is the page "Empfänger" with the draft as filter; what was typed is stored first.
  async function showList(part: 'included' | 'excluded') {
    if (draftId === null || listBusy) return;
    listBusy = true;
    const stored = await beforeList();
    listBusy = false;
    if (stored) geheZu(`/empfaenger?campaign=${draftId}&campaign_part=${part}`);
  }
  const linkClass = 'cursor-pointer border-0 bg-transparent p-0 py-1 text-sm underline underline-offset-4 disabled:opacity-60';
  const rule = $derived.by(() => {
    const tags = mayChoose ? pickedTags : saved;
    if (!tags.length) return 'Alle, die den Newsletter abonniert haben.';
    return `Personen ${withTags(tags, mayChoose ? match : null)}.`;
  });

  // Who has the tag and still gets nothing: neither subscribed nor entered themselves.
  function leftOut(n: number) {
    if (n === 0) return '';
    const has = picked.length > 1 ? 'passende Tags' : 'den Tag';
    const why = 'aber weder den Newsletter abonniert noch sich selbst dafür eingetragen';
    return n === 1 ? ` 1 weitere Person hat ${has}, ${why}, und erhält die Mail nicht.` : ` ${zahl(n)} weitere Personen haben ${has}, ${why}, und erhalten die Mail nicht.`;
  }

  function hint() {
    if (gone.length) return 'Ein gewählter Tag wurde gelöscht. Bitte den Haken entfernen und neu wählen.';
    if (!picked.length) return 'Alle, die den Newsletter abonniert haben.';
    if (countFailed) return 'Die Empfänger konnten nicht gezählt werden.';
    if (!selection) return 'Empfänger werden gezählt …';
    const word = picked.length > 1 ? 'diese Tags' : 'diesen Tag';
    const none = selection.recipients === 0 ? ' Freigeben geht erst, wenn jemand dazu passt.' : '';
    return `Geht an ${people(selection.recipients)} ${withTags(pickedTags, match)}. Es zählt, wer den Newsletter abonniert oder sich selbst für ${word} eingetragen hat; jede Mail hat einen Link zum Abmelden.${leftOut(selection.without_proof)}${none}`;
  }
</script>

<div class="flex flex-col gap-2">
  <div class="flex items-baseline justify-between gap-2">
    <h3 class="m-0 text-sm font-semibold">Empfänger</h3>
    {#if offered && !isNew && !gone.length}
      <button type="button" class="cursor-pointer border-0 bg-transparent p-0 py-1 text-sm underline underline-offset-4" aria-expanded={open} onclick={() => (opened = !opened)}>{open ? 'Fertig' : 'Ändern'}</button>
    {/if}
  </div>
  {#if count !== null}
    <p class="m-0 text-xl font-semibold leading-tight">{people(count)}</p>
    <div class="flex flex-wrap items-baseline gap-x-4">
      {#if draftId !== null && canList && count > 0}
        <button type="button" class={linkClass} disabled={listBusy} onclick={() => showList('included')}>Liste ansehen</button>
      {/if}
      {#if excludedTotal > 0 && count === 0}
        <p class="m-0 py-1 text-sm font-medium">Warum niemand dabei ist</p>
      {:else if excludedTotal > 0}
        <button type="button" class={linkClass} aria-expanded={showExcluded} onclick={() => (showExcluded = !showExcluded)}>Nicht dabei: {zahl(excludedTotal)}</button>
      {/if}
    </div>
    {#if excludedTotal > 0}
      {#if showExcluded || count === 0}
        <ul class="m-0 flex list-none flex-col gap-1 p-0 text-sm" aria-label="Nicht dabei">
          {#each excluded as e (e.reason)}
            <li><span class="font-medium">{zahl(e.count)}</span> {e.label}</li>
          {/each}
        </ul>
        {#if draftId !== null && canList}
          <button type="button" class="{linkClass} self-start" disabled={listBusy} onclick={() => showList('excluded')}>Wer nicht dabei ist, ansehen</button>
        {:else if draftId !== null}
          <p class="m-0 text-sm text-muted-foreground">Die Liste der Personen sehen nur, wem die Verwaltung das Lesen der Empfänger erlaubt hat.</p>
        {/if}
      {/if}
    {/if}
    {#if changed && draftId !== null && canList}
      <p class="m-0 text-xs text-muted-foreground">Die Zahl gilt für Ihre Auswahl; sie wird beim Öffnen der Liste gespeichert.</p>
    {/if}
  {/if}

  {#if open}
    <fieldset class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0" disabled={busy} aria-describedby="audience-hinweis">
      <legend class="sr-only">Empfänger</legend>
      <p class="m-0 text-sm text-muted-foreground">Ohne Haken geht der Newsletter an alle Abonnenten. Mit Haken nur an Personen mit diesen Tags.</p>
      <div class="flex flex-col gap-2">
        {#each choices as t (t.id)}
          <label class="flex items-start gap-2 text-sm">
            <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" checked={picked.includes(t.id)} onchange={(e) => toggle(t.id, e.currentTarget.checked)} />
            <span class="min-w-0 break-words">Tag „{t.name}“ <span class="text-muted-foreground">({people(t.recipients)})</span></span>
          </label>
        {/each}
        {#each gone as t (t.id)}
          <label class="flex items-start gap-2 text-sm">
            <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" checked onchange={() => toggle(t.id, false)} />
            <span>Gelöschter Tag</span>
          </label>
        {/each}
      </div>
      {#if picked.length > 1}
        <div class="mt-1 flex flex-col gap-2 rounded-md border p-3" role="radiogroup" aria-labelledby="match-title">
          <span id="match-title" class="text-sm font-medium">Wer bekommt die Mail?</span>
          <label class="flex items-start gap-2 text-sm">
            <input type="radio" name="tag-match" value="any" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" bind:group={match} />
            <span><strong>oder</strong>: wer mindestens einen dieser Tags hat</span>
          </label>
          <label class="flex items-start gap-2 text-sm">
            <input type="radio" name="tag-match" value="all" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" bind:group={match} />
            <span><strong>und</strong>: nur wer alle diese Tags hat</span>
          </label>
        </div>
      {/if}
      <p id="audience-hinweis" class="m-0 text-sm" aria-live="polite">{hint()}</p>
      {#if countFailed}<Button type="button" variant="outline" size="sm" class="self-start" onclick={() => recount++}>Erneut zählen</Button>{/if}
    </fieldset>
  {:else if failed && editable}
    {#if saved.length}<p class="m-0 text-sm">{rule}</p>{/if}
    <Ladefehler text={isNew ? 'Die Empfängerauswahl konnte nicht geladen werden. Anlegen geht erst, wenn sie da ist.' : 'Die Empfängerauswahl konnte nicht geladen werden.'} erneut={retry} />
  {:else if mayChoose === null && editable && app.darf('versand.bearbeiten')}
    <Laden karten={0}>
      <p class="m-0 text-sm"><span class="laden-wert">Alle, die den Newsletter abonniert haben.</span></p>
    </Laden>
  {:else}
    <p class="m-0 text-sm text-muted-foreground">{rule}</p>
  {/if}
</div>
