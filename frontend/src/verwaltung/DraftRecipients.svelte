<script lang="ts">
  // Who gets the mail: the number as the title of the column "Versand", in one line who that is and who is left out.
  // "Ändern" opens the list of people and the choice by tag.
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, geheZu, href, zahl } from './api.svelte';
  import { allIds, buckets, wantedIds, type AudienceCount, type AudienceTag, type Bucket, type Excluded, type Picked, type TagChoice } from './audience';
  import Laden from './Laden.svelte';
  import Ladefehler from './Ladefehler.svelte';


  let {
    picked = $bindable(),
    choices,
    // Null until the list has loaded: unknown is not the same as "not allowed".
    mayChoose,
    failed,
    retry,
    saved,
    savedCount,
    savedExcluded,
    savedSentence,
    beforeList,
    changed,
    editable,
    isNew,
    draftId,
    busy,
  }: {
    picked: Picked;
    choices: TagChoice[];
    mayChoose: boolean | null;
    failed: boolean;
    retry: () => void;
    saved: AudienceTag[];
    /** The saved audience in words (`mit dem Tag „A“ …`); null without a tag. */
    savedSentence: string | null;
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
    const query = chosen.length && mayChoose ? `all=${picked.all.join(',')}&any=${picked.any.join(',')}&none=${picked.none.join(',')}${draftId === null ? '' : `&versand=${draftId}`}` : '';
    selection = null;
    countFailed = false;
    if (!query) return;
    let current = true;
    void anfrage<{ selection: AudienceCount }>('GET', `campaigns/tags?${query}`).then((r) => {
      if (!current) return;
      if (r.status === 200) selection = r.daten.selection;
      else countFailed = true;
    });
    return () => (current = false);
  });

  // A tag sits in one bucket only: moving it takes it out of the others.
  function move(tag: number, to: Bucket | null) {
    const next: Picked = { all: picked.all.filter((t) => t !== tag), any: picked.any.filter((t) => t !== tag), none: picked.none.filter((t) => t !== tag) };
    if (to) next[to] = [...next[to], tag];
    picked = next;
  }
  const bucketOf = (tag: number) => buckets.find(([b]) => picked[b].includes(tag))?.[0] ?? null;
  const chosen = $derived(allIds(picked));

  const people = (n: number) => (n === 1 ? '1 Person' : `${zahl(n)} Personen`);
  // Chosen tags in the order of the list, a deleted one last: the words then match the server's.
  const gone = $derived<AudienceTag[]>(mayChoose ? chosen.filter((id) => !choices.some((t) => t.id === id)).map((id) => ({ id, name: null })) : []);
  const offered = $derived(editable && !!mayChoose && (choices.length > 0 || chosen.length > 0));
  // A deleted tag has to be fixed, so the choice is open for it.
  const open = $derived(offered && (opened || gone.length > 0));
  const count = $derived(changed ? (chosen.length ? (selection?.recipients ?? null) : null) : savedCount);
  const excluded = $derived<Excluded[]>(changed ? (chosen.length ? (selection?.excluded ?? []) : []) : savedExcluded);
  const excludedTotal = $derived(excluded.reduce((n, e) => n + e.count, 0));
  const canList = $derived(app.darf('kontakte.lesen'));
  const listable = $derived(draftId !== null && canList && (count ?? 0) > 0);
  let listBusy = $state(false);
  // The list is the page "Empfänger" with the draft as filter; what was typed is stored first.
  async function showList(part: 'included' | 'excluded') {
    if (draftId === null || listBusy) return;
    listBusy = true;
    const stored = await beforeList();
    listBusy = false;
    if (stored) geheZu(`/recipients?campaign=${draftId}&campaign_part=${part}`);
  }
  const linkClass = 'cursor-pointer border-0 bg-transparent p-0 py-1 text-sm underline underline-offset-4 disabled:opacity-60';
  const rule = $derived(savedSentence ? `Personen ${savedSentence}.` : 'Alle, die den Newsletter abonniert haben.');
  // The same in the fewest words, under the number.
  const short = $derived.by(() => {
    if (changed && chosen.length) return selection ? `Personen ${selection.sentence}` : 'Neue Auswahl';
    if (changed) return 'Alle Angemeldeten';
    return savedSentence ? `Personen ${savedSentence}` : 'Alle Angemeldeten';
  });
  // Nobody has signed up at all: the ways to addresses, not a choice of tags.
  const none = $derived(count === 0 && !chosen.length && !savedSentence);

  // Who has the tag and still gets nothing: did not subscribe to the newsletter.
  function leftOut(n: number) {
    if (n === 0) return '';
    const has = wantedIds(picked).length > 1 ? 'passende Tags' : 'den Tag';
    const why = 'aber den Newsletter nicht abonniert';
    return n === 1 ? ` 1 weitere Person hat ${has}, ${why}, und erhält die Mail nicht.` : ` ${zahl(n)} weitere Personen haben ${has}, ${why}, und erhalten die Mail nicht.`;
  }

  function hint() {
    if (gone.length) return 'Ein gewählter Tag wurde gelöscht. Bitte den Haken entfernen und neu wählen.';
    if (!chosen.length) return 'Alle, die den Newsletter abonniert haben.';
    if (countFailed) return 'Die Empfänger konnten nicht gezählt werden.';
    if (!selection) return 'Empfänger werden gezählt …';
    const wanted = wantedIds(picked).length;
    const none = selection.recipients === 0 ? ' Freigeben geht erst, wenn jemand dazu passt.' : '';
    if (!wanted) return `Geht an ${people(selection.recipients)}: alle, die den Newsletter abonniert haben, ${selection.sentence}; jede Mail hat einen Link zum Abmelden.${none}`;
    const word = wanted > 1 ? 'diese Tags' : 'diesen Tag';
    return `Geht an ${people(selection.recipients)} ${selection.sentence}. Es zählt, wer den Newsletter abonniert hat und ${word} hat; jede Mail hat einen Link zum Abmelden.${leftOut(selection.without_proof)}${none}`;
  }
</script>

<div class="flex flex-col gap-2">
  <div class="flex items-baseline justify-between gap-2">
    <h2 class="m-0 text-lg font-semibold">{isNew || count === null ? 'Empfänger' : `An ${people(count)}`}</h2>
    {#if (offered || listable) && !gone.length}
      <button type="button" class="cursor-pointer border-0 bg-transparent p-0 py-1 text-sm underline underline-offset-4 pointer-coarse:min-h-11" aria-expanded={opened} onclick={() => (opened = !opened)}>{opened ? 'Fertig' : 'Ändern'}</button>
    {/if}
  </div>
  <p class="m-0 flex flex-wrap items-baseline gap-x-1.5 text-sm text-muted-foreground">
    <span>{short}</span>
    {#if excludedTotal > 0 && count !== 0}
      <span aria-hidden="true">·</span>
      <button type="button" class="{linkClass} !py-0 pointer-coarse:min-h-11" aria-expanded={showExcluded} onclick={() => (showExcluded = !showExcluded)}>{zahl(excludedTotal)} nicht dabei</button>
    {/if}
  </p>
  {#if none}
    <p class="m-0 text-sm">
      Noch ist niemand angemeldet.
      {#if app.darf('import.ausfuehren')}<a class="quiet-link" href={href('/import')}>Liste importieren</a>{/if}
      {#if app.darf('kontakte.lesen')}{' · '}<a class="quiet-link" href={href('/forms')}>Formular anlegen</a>{/if}
    </p>
  {/if}
  {#if excludedTotal > 0 && count === 0}<p class="m-0 text-sm font-medium">Warum niemand dabei ist</p>{/if}
  {#if excludedTotal > 0 && (showExcluded || count === 0)}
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
  {#if opened && listable}
    <button type="button" class="{linkClass} self-start pointer-coarse:min-h-11" disabled={listBusy} onclick={() => showList('included')}>Liste ansehen</button>
  {/if}
  {#if changed && draftId !== null && canList}
    <p class="m-0 text-xs text-muted-foreground">Die Zahl gilt für Ihre Auswahl; sie wird beim Öffnen der Liste gespeichert.</p>
  {/if}
  {#if open}
    <fieldset class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0" disabled={busy} aria-describedby="audience-hinweis">
      <legend class="sr-only">Empfänger</legend>
      <p class="m-0 text-sm text-muted-foreground">Ohne Haken geht der Newsletter an alle Abonnenten. Mit Haken nur an Personen mit diesen Tags; im Fach legen Sie fest, ob sie alle, mindestens einen oder keinen davon haben müssen.</p>
      <div class="flex flex-col gap-2">
        {#each choices as t (t.id)}
          {@const bucket = bucketOf(t.id)}
          <div class="flex flex-col gap-1">
            <label class="flex items-start gap-2 text-sm">
              <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" checked={bucket !== null} onchange={(e) => move(t.id, e.currentTarget.checked ? 'any' : null)} />
              <span class="min-w-0 break-words">Tag „{t.name}“ <span class="text-muted-foreground">({people(t.recipients)})</span></span>
            </label>
            {#if bucket}
              <select class="ml-6 h-9 min-w-0 rounded-md xl:ml-0 border bg-background px-2 text-sm" aria-label="Fach für Tag „{t.name}“" value={bucket} onchange={(e) => move(t.id, e.currentTarget.value as Bucket)}>
                {#each buckets as [value, label] (value)}<option {value}>{label}</option>{/each}
              </select>
            {/if}
          </div>
        {/each}
        {#each gone as t (t.id)}
          <label class="flex items-start gap-2 text-sm">
            <input type="checkbox" class="mt-0.5 size-4 shrink-0 accent-[var(--color-brand)]" checked onchange={() => move(t.id, null)} />
            <span>Gelöschter Tag</span>
          </label>
        {/each}
      </div>
      <p id="audience-hinweis" class="m-0 text-sm" aria-live="polite">{hint()}</p>
      {#if countFailed}<Button type="button" variant="outline" size="sm" class="self-start" onclick={() => recount++}>Erneut zählen</Button>{/if}
    </fieldset>
  {:else if failed && editable}
    {#if saved.length}<p class="m-0 text-sm">{rule}</p>{/if}
    <Ladefehler text={isNew ? 'Die Empfängerauswahl konnte nicht geladen werden. Anlegen geht erst, wenn sie da ist.' : 'Die Empfängerauswahl konnte nicht geladen werden.'} erneut={retry} />
  {/if}
</div>
