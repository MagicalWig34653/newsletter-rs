<script lang="ts" module>
  export type VersionItem = { id: number; subject: string; when: string; excerpt?: string };
  export type VersionContent = { subject: string; text: string; html: string | null; blocks?: unknown };
</script>

<script lang="ts">
  // Version history of one mail or page: pick an earlier version, look at it, compare it with what is there now and
  // bring it back. The same dialog for drafts and for the mails and pages readers get.
  import { untrack, type Snippet } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  let {
    open = $bindable(false),
    versions,
    failed = null,
    reload,
    content,
    current,
    frame,
    intro,
    empty,
    canRestore,
    restoreNote,
    restore,
  }: {
    open: boolean;
    versions: VersionItem[] | null;
    failed?: string | null;
    reload?: () => void;
    /** What a version holds; a string says why it cannot be shown. */
    content: (id: number) => Promise<VersionContent | string>;
    current: VersionContent;
    /** Shows one content the way readers get it. */
    frame: Snippet<[VersionContent]>;
    intro: string;
    empty: string;
    canRestore: boolean;
    /** Said before restoring: what happens to the content of now. */
    restoreNote: string;
    /** Null when restored, otherwise why not. */
    restore: (id: number) => Promise<string | null>;
  } = $props();

  let picked = $state<number | null>(null);
  let shown = $state<VersionContent | null>(null);
  let problem = $state<string | null>(null);
  let view = $state<'preview' | 'compare'>('preview');
  let asking = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let request = 0;
  // What each listed version holds, loaded one after the other for the notes in the list.
  let loading = 0;
  let contents = $state.raw<Record<number, VersionContent>>({});

  const item = $derived(versions?.find((v) => v.id === picked) ?? null);

  async function pick(id: number) {
    const mine = ++request;
    picked = id;
    shown = null;
    problem = null;
    asking = false;
    error = null;
    const c = await content(id);
    if (mine !== request) return;
    if (typeof c === 'string') problem = c;
    else shown = c;
  }

  $effect(() => {
    if (open)
      untrack(() => {
        request++;
        picked = null;
        shown = null;
        problem = null;
        asking = false;
        error = null;
        view = 'preview';
      });
  });
  $effect(() => {
    const list = open ? versions : null;
    untrack(() => {
      contents = {};
      loading++;
      if (list) void loadContents(list);
    });
  });
  async function loadContents(list: VersionItem[]) {
    const mine = ++loading;
    for (const v of list) {
      const c = await content(v.id);
      if (mine !== loading) return;
      if (typeof c !== 'string') contents = { ...contents, [v.id]: c };
    }
  }
  // With room for both, the newest version is open right away; on a phone the list comes first.
  $effect(() => {
    if (open && versions?.length && window.matchMedia('(min-width: 768px)').matches) untrack(() => picked === null && void pick(versions[0].id));
  });

  async function bringBack() {
    if (picked === null) return;
    busy = true;
    error = await restore(picked);
    busy = false;
    if (error === null) open = false;
  }

  // Line by line: which lines only the version has ("ins": they come back) and which only today's mail ("del").
  // Images are their own lines, shown as a picture: nobody can read an address or an embedding key.
  type Picture = { id: string; embedded: boolean; alt: string; thumb: string | null };
  type Read = { lines: string[]; words: string[]; links: string[]; pictures: Picture[] };
  type Line = { kind: 'same' | 'ins' | 'del'; text: string; picture?: Picture; label?: string };
  const PICTURE = '\u0001';
  const clean = (t: string) => t.split('\n').map((l) => l.replace(/\s+/g, ' ').trim()).filter(Boolean);
  const readable = (line: string) =>
    line.replace(/[^\s()]*(?:cid:media-|\/(?:media|photos)\/)[A-Za-z0-9_-]+[^\s()]*/g, 'Datei aus „Medien“').replace(/cid:[^\s()]+/g, 'eingebettete Datei');

  function picture(img: Element): Picture {
    const src = img.getAttribute('src') ?? '';
    const token = src.match(/(?:cid:media-|\/media\/|\/photos\/)([A-Za-z0-9_-]+)/)?.[1];
    // "v" keeps looking at it out of the image's fetch count.
    const thumb = token ? `/media/${token}/preview?v=1` : /^(https:|data:image\/)/.test(src) ? src : null;
    return { id: token ?? src, embedded: src.startsWith('cid:'), alt: img.getAttribute('alt') ?? '', thumb };
  }
  /** An HTML mail as the person reads it: the words, where links lead, and the pictures. */
  function read(c: VersionContent): Read {
    const html = c.html?.trim() ?? '';
    const doc = new DOMParser().parseFromString(
      html.replace(/<(style|script|head|title)[\s\S]*?<\/\1>/gi, '').replace(/<\/(p|div|h[1-6]|li|tr|table|ul|ol|blockquote)>|<br\s*\/?>/gi, '\n').replace(/<\/t[dh]>/gi, ' '),
      'text/html',
    );
    const words = clean(doc.body.textContent ?? '');
    const links: string[] = [];
    for (const a of doc.querySelectorAll('a[href]')) {
      links.push(a.getAttribute('href') ?? '');
      a.append(` (Link: ${a.getAttribute('href')})`);
    }
    const pictures: Picture[] = [];
    for (const img of doc.querySelectorAll('img')) img.replaceWith(`\n${PICTURE}${pictures.push(picture(img)) - 1}\n`);
    return { lines: clean(doc.body.textContent ?? ''), words, links, pictures };
  }
  const key = (p: Picture) => JSON.stringify([p.id, p.embedded, p.alt]);

  /** What a changed picture line says about itself, seen against the pictures of the other side. */
  function pictureLabel(p: Picture, mine: Picture[], other: Picture[]): string {
    const same = other.find((o) => o.id === p.id);
    if (!same) return other.some((o) => !mine.some((m) => m.id === o.id)) ? 'Bild geändert' : 'Bild';
    if (same.embedded !== p.embedded) return p.embedded ? 'Bild eingebettet' : 'Bild als Link';
    return same.alt !== p.alt ? 'Bildbeschreibung geändert' : 'Bild verschoben';
  }

  function compare(then: VersionContent, now: VersionContent): Line[] {
    // A mail with HTML is read as the person sees it: the words of the HTML, then the separate plain-text version.
    const sides = [read(now), read(then)];
    const said = sides.map((s) => s.lines.filter((l) => !l.startsWith(PICTURE)));
    // The plain-text version is listed unless both HTML versions already say it (then it adds nothing).
    const entries = (c: VersionContent, side: Read): { key: string; text: string; picture?: Picture }[] => [
      ...[`Betreff: ${c.subject}`].map((l) => ({ key: l, text: l })),
      ...side.lines.map((l) => {
        if (!l.startsWith(PICTURE)) return { key: l, text: readable(l) };
        const p = side.pictures[Number(l.slice(1))];
        return { key: PICTURE + key(p), text: p.alt ? `„${p.alt}“` : 'ohne Beschreibung', picture: p };
      }),
      ...clean(c.text)
        .filter((l) => !c.html?.trim() || !said.every((m) => m.some((h) => h.includes(l) || l.includes(h))))
        .map((l) => (c.html?.trim() ? `Textfassung: ${l}` : l))
        .map((l) => ({ key: l, text: readable(l) })),
    ];
    const a = entries(now, sides[0]).slice(0, 600);
    const b = entries(then, sides[1]).slice(0, 600);
    // Longest common subsequence.
    const rest = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
    for (let i = a.length - 1; i >= 0; i--)
      for (let j = b.length - 1; j >= 0; j--) rest[i][j] = a[i].key === b[j].key ? rest[i + 1][j + 1] + 1 : Math.max(rest[i + 1][j], rest[i][j + 1]);
    const out: Line[] = [];
    const push = (kind: Line['kind'], e: (typeof a)[number]) => {
      const [mine, other] = kind === 'ins' ? [sides[1], sides[0]] : [sides[0], sides[1]];
      out.push({ kind, text: e.text, picture: e.picture, label: e.picture && (kind === 'same' ? 'Bild' : pictureLabel(e.picture, mine.pictures, other.pictures)) });
    };
    let i = 0;
    let j = 0;
    while (i < a.length || j < b.length) {
      if (i < a.length && j < b.length && a[i].key === b[j].key) {
        push('same', a[i]);
        i++;
        j++;
      } else if (j >= b.length || (i < a.length && rest[i + 1][j] >= rest[i][j + 1])) push('del', a[i++]);
      else push('ins', b[j++]);
    }
    return out;
  }
  const identical = (c: VersionContent) => compare(c, current).every((l) => l.kind === 'same') && (c.html ?? '') === (current.html ?? '');

  /** What the step from `older` to `newer` changed, in a few words, so that entries can be told apart. */
  function changes(older: VersionContent, newer: VersionContent): string {
    const [a, b] = [read(older), read(newer)];
    const differs = (x: unknown, y: unknown) => JSON.stringify(x) !== JSON.stringify(y);
    const what = [
      older.subject !== newer.subject && 'Betreff',
      (older.html?.trim() || newer.html?.trim() ? differs(a.words, b.words) : differs(clean(older.text), clean(newer.text))) && 'Text',
      differs(a.pictures.map(key), b.pictures.map(key)) && 'Bild',
      differs(a.links, b.links) && 'Link',
    ].filter(Boolean);
    if (what.length) return what.join(', ');
    if ((older.html ?? '') !== (newer.html ?? '')) return 'Farben oder Aufbau';
    return differs(clean(older.text), clean(newer.text)) ? 'Textfassung' : '';
  }
  /** Per entry: it is what is there now, or what was changed after it. */
  const notes = $derived(
    Object.fromEntries(
      (versions ?? []).map((v, n) => {
        const mine = contents[v.id];
        const newer = n === 0 ? current : contents[versions![n - 1].id];
        if (!mine || !newer) return [v.id, ''];
        if (n === 0 && identical(mine)) return [v.id, 'Jetziger Stand'];
        const what = changes(mine, newer);
        return [v.id, what ? `Danach geändert: ${what}` : ''];
      }),
    ),
  );
  const diff = $derived(shown ? compare(shown, current) : []);
  const changed = $derived(diff.some((l) => l.kind !== 'same'));
  // Same words, but the HTML itself differs: only colours, spacing or layout changed.
  const onlyLayout = $derived(!changed && !!shown && (shown.html ?? '') !== (current.html ?? ''));
  const isNow = $derived(!!shown && !changed && !onlyLayout);
  const tab = 'inline-flex h-9 cursor-pointer items-center rounded-md border-0 bg-transparent px-3 text-sm font-medium aria-pressed:bg-background aria-pressed:shadow-sm';
</script>

{#snippet row(l: Line)}
  {#if l.picture}
    <span class="flex items-center gap-2 py-1">
      {#if l.picture.thumb}<img src={l.picture.thumb} alt="" class="h-12 w-16 shrink-0 rounded border bg-background object-contain" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = 'hidden')} />{/if}
      <span><span class="font-semibold">{l.label}</span> · {l.text}</span>
    </span>
  {:else}{l.text}{/if}
{/snippet}

<Dialog.Root bind:open>
  <Dialog.Content class="flex max-h-[calc(100dvh-2rem)] flex-col overflow-y-auto sm:max-w-[min(80rem,calc(100%-2rem))]" data-testid="version-history">
    <Dialog.Header>
      <Dialog.Title>Frühere Fassungen</Dialog.Title>
      <Dialog.Description>{intro}</Dialog.Description>
    </Dialog.Header>
    {#if failed}
      <Meldung>{failed} {#if reload}<button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline" onclick={reload}>Erneut versuchen</button>{/if}</Meldung>
    {:else if !versions}
      <Laden text="Frühere Fassungen werden geladen …" />
    {:else if !versions.length}
      <p class="m-0 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">{empty}</p>
    {:else}
      <div class="grid min-w-0 gap-4 md:grid-cols-[17rem_minmax(0,1fr)] md:items-start">
        <ul class="m-0 flex list-none flex-col gap-2 p-0 {picked === null ? '' : 'max-md:hidden'}" aria-label="Fassungen">
          {#each versions as v, n (v.id)}
            <li>
              <button type="button" class="flex w-full cursor-pointer flex-col gap-0.5 rounded-lg border bg-background p-3 text-left hover:bg-muted aria-pressed:border-primary aria-pressed:bg-muted" aria-pressed={picked === v.id} aria-label="Fassung {v.when}: {v.subject}{notes[v.id] ? `, ${notes[v.id]}` : ''}" onclick={() => void pick(v.id)}>
                <span class="text-xs text-muted-foreground"><span class="font-semibold text-foreground">Fassung {versions.length - n}</span> · {v.when}</span>
                <span class="w-full truncate text-sm font-medium">{v.subject}</span>
                {#if notes[v.id]}<span class="text-xs {notes[v.id] === 'Jetziger Stand' ? 'w-fit rounded bg-primary px-1.5 py-0.5 font-semibold text-primary-foreground' : 'font-medium'}">{notes[v.id]}</span>{/if}
                {#if v.excerpt}<span class="line-clamp-2 text-xs text-muted-foreground">{v.excerpt}</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
        <div class="flex min-w-0 flex-col gap-3 {picked === null ? 'max-md:hidden' : ''}">
          {#if !item}
            <p class="m-0 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">Wählen Sie links eine Fassung, um sie anzusehen.</p>
          {:else}
            <div class="md:hidden"><Button type="button" variant="ghost" size="sm" onclick={() => (picked = null)}><ArrowLeft size={16} aria-hidden="true" />Alle Fassungen</Button></div>
            <div class="flex flex-wrap items-center justify-between gap-2">
              <div class="flex gap-1 rounded-lg bg-muted p-1" role="group" aria-label="Ansicht">
                <button type="button" class={tab} aria-pressed={view === 'preview'} onclick={() => (view = 'preview')}>Vorschau</button>
                <button type="button" class={tab} aria-pressed={view === 'compare'} onclick={() => (view = 'compare')}>Vergleich</button>
              </div>
              {#if isNow}<span class="text-sm text-muted-foreground">Das ist der jetzige Stand.</span>
              {:else if canRestore && !asking}<Button type="button" disabled={!shown} onclick={() => (asking = true)}>Wiederherstellen …</Button>{/if}
            </div>
            {#if asking}
              <div class="flex flex-wrap items-center gap-2 rounded-md bg-muted p-3">
                <span class="text-sm">Die Fassung {item.when} wiederherstellen? {restoreNote}</span>
                <Button type="button" disabled={busy} onclick={() => void bringBack()}>{busy ? 'Wird wiederhergestellt …' : 'Wiederherstellen'}</Button>
                <Button type="button" variant="outline" disabled={busy} onclick={() => (asking = false)}>Abbrechen</Button>
              </div>
            {/if}
            {#if error}<Meldung>{error}</Meldung>{/if}
            {#if problem}
              <Meldung>{problem} <button type="button" class="cursor-pointer border-0 bg-transparent p-0 font-semibold underline" onclick={() => picked !== null && void pick(picked)}>Erneut versuchen</button></Meldung>
            {:else if !shown}
              <Laden text="Fassung wird geladen …" />
            {:else if view === 'preview'}
              <section class="min-w-0" aria-label="Diese Fassung">{@render frame(shown)}</section>
            {:else}
              <div class="flex flex-col gap-2 rounded-lg border p-3" data-testid="version-diff">
                <h3 class="m-0 text-sm font-semibold">Unterschiede</h3>
                {#if changed}
                  <p class="m-0 text-xs text-muted-foreground"><ins class="version-ins">Grün</ins> kommt beim Wiederherstellen zurück, <del class="version-del">rot</del> fällt weg.</p>
                  <div class="max-h-60 overflow-auto text-sm break-words">
                    {#each diff as l, i (i)}
                      {#if l.kind === 'ins'}<ins class="version-ins block">{@render row(l)}</ins>
                      {:else if l.kind === 'del'}<del class="version-del block">{@render row(l)}</del>
                      {:else}<span class="block text-muted-foreground">{@render row(l)}</span>{/if}
                    {/each}
                  </div>
                {:else}
                  <p class="m-0 text-sm text-muted-foreground">{onlyLayout ? 'Betreff und Wortlaut sind gleich. Nur Farben, Abstände oder Aufbau des HTML unterscheiden sich, siehe die beiden Ansichten darunter.' : 'Diese Fassung und der jetzige Stand sind gleich.'}</p>
                {/if}
              </div>
              <div class="grid min-w-0 gap-3 lg:grid-cols-2">
                <section class="flex min-w-0 flex-col gap-2" aria-label="Diese Fassung"><h3 class="m-0 text-sm font-semibold">Diese Fassung</h3>{@render frame(shown)}</section>
                <section class="flex min-w-0 flex-col gap-2" aria-label="Jetzt"><h3 class="m-0 text-sm font-semibold">Jetzt</h3>{@render frame(current)}</section>
              </div>
            {/if}
          {/if}
        </div>
      </div>
    {/if}
  </Dialog.Content>
</Dialog.Root>

<style>
  .version-ins {
    background: color-mix(in oklab, #16a34a 22%, transparent);
    text-decoration: none;
  }
  .version-del {
    background: color-mix(in oklab, #dc2626 22%, transparent);
  }
</style>
