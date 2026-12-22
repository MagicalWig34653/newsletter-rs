<script lang="ts">
  // What to do when nothing matches. Every step is counted first: only steps that bring recipients back are offered,
  // each with its number, so no step ends at zero again. The restriction that causes the empty result is named, steps
  // that would show the very same recipients are offered once, and exactly one step is the main action.
  import { Button } from '$lib/components/ui/button';
  import { anfrage, zahl } from './api.svelte';
  import { kindKeys, type Values } from './filter-kinds';

  let {
    values,
    search,
    apply,
    clearSearch,
    reset,
  }: {
    values: Values;
    search: string;
    apply: (next: Values) => void;
    clearSearch: () => void;
    reset: () => void;
  } = $props();

  type Probe = {
    // The restriction the step removes (the kind, or '' for the search); undefined when it only relaxes the tags.
    removes?: string;
    lead: string;
    button: string;
    params: Values;
    run: () => void;
  };
  type Way = { text: string; button: string; run: () => void };
  type Hits = { gesamt: number; empfaenger: { id: number }[] };
  let ways = $state<Way[]>([]);
  let cause = $state('');
  let loaded = $state(false);
  const filters = $derived(Object.keys(kindKeys).filter((kind) => kindKeys[kind].some((k) => values[k])));
  const restrictions = $derived(filters.length + (search ? 1 : 0));
  // The reset only differs from a single step when at least two things are active; it never speaks of a search that is not there.
  const resetLabel = $derived(search ? 'Suche und Filter zurücksetzen' : 'Alle Filter zurücksetzen');

  const quoted = (name: string) => `„${name}“`;
  const listed = (items: string[]) => (items.length > 1 ? items.slice(0, -1).join(', ') + ' und ' + items[items.length - 1] : items[0]);
  const capital = (text: string) => text[0].toUpperCase() + text.slice(1);

  /** Names the restrictions that bring recipients back when they are taken away one at a time. */
  function explain(causes: string[], kinds: string[], text: string): string {
    const noun = (name: string) => (name === '' ? `die Suche ${quoted(text)}` : `der Filter ${quoted(name)}`);
    if (causes.length === 1) return capital(noun(causes[0])) + ' schließt alle aus, die die übrigen Filter durchlassen.';
    if (causes.length > 1) {
      if (causes.every((c) => c !== '')) return `Die Filter ${listed(causes.map(quoted))} passen nicht zusammen.`;
      return capital(listed(causes.map(noun))) + ' passen nicht zusammen.';
    }
    if (kinds.length + (text ? 1 : 0) === 2) return `Weder ${[...kinds.map(noun), ...(text ? [noun('')] : [])].join(' noch ')} findet für sich einen Empfänger.`;
    return 'Erst wenn mehrere Einschränkungen wegfallen, gibt es wieder Empfänger.';
  }

  $effect(() => {
    const current = { ...values };
    const text = search;
    const active = [...filters];
    let cancelled = false;
    loaded = false;
    const withSearch = (params: Values): Values => ({ ...params, ...(text ? { search: text } : {}) });
    const probes: Probe[] = [];
    // „Muss alle haben“ with several tags: let one of them be enough. Not offered when the bucket „mindestens
    // einen“ is already filled, because the two would be merged and the person's own condition would be lost.
    const required = current.tags_all?.split(',').filter(Boolean) ?? [];
    if (required.length > 1 && !current.tags_any) {
      const { tags_all, ...rest } = current;
      probes.push({
        lead: 'Wenn ein passender Tag reicht,',
        button: 'Ein passender Tag reicht',
        params: withSearch({ ...rest, tags_any: tags_all }),
        run: () => apply({ ...rest, tags_any: tags_all }),
      });
    }
    for (const kind of active) {
      const params = { ...current };
      for (const k of kindKeys[kind]) delete params[k];
      probes.push({
        removes: kind,
        lead: `Ohne den Filter ${quoted(kind)}`,
        button: `Filter ${quoted(kind)} entfernen`,
        params: withSearch(params),
        run: () => apply(params),
      });
    }
    if (text) probes.push({ removes: '', lead: `Ohne die Suche ${quoted(text)}`, button: 'Suche entfernen', params: current, run: clearSearch });
    const count = async (params: Values): Promise<Hits> => {
      const result = await anfrage<Hits>('GET', 'recipients?' + new URLSearchParams(params).toString());
      return result.status === 200 ? result.daten : { gesamt: 0, empfaenger: [] };
    };
    (async () => {
      // Tags nobody has together: asked on their own, without any other restriction.
      const several = required.length > 1;
      const [alone, tagList, counted] = await Promise.all([
        several ? count({ tags_all: current.tags_all }) : null,
        several ? anfrage<{ id: number; name: string }[]>('GET', 'tags') : null,
        Promise.all(probes.map(async (p) => ({ p, hits: await count(p.params) }))),
      ]);
      if (cancelled) return;
      const tagNames = tagList?.status === 200 ? required.map((id) => tagList.daten.find((t) => String(t.id) === id)?.name) : [];
      const contradiction = !!alone && alone.gesamt === 0 && tagNames.length > 0 && tagNames.every(Boolean);
      // The same recipients twice are one step; the first one stays (relaxing the tags keeps more of the person's intent).
      const seen = new Set<string>();
      let helpful = counted
        .filter((c) => c.hits.gesamt > 0)
        .filter((c) => {
          const key = c.hits.gesamt + ':' + c.hits.empfaenger.map((e) => e.id).join(',');
          if (seen.has(key)) return false;
          seen.add(key);
          return true;
        });
      // Main action: the step that answers the named cause. For tags nobody has together that is relaxing them (it
      // stays first); otherwise the step that brings back the most recipients.
      if (!contradiction) helpful = helpful.map((c, i) => ({ c, i })).sort((a, b) => b.c.hits.gesamt - a.c.hits.gesamt || a.i - b.i).map((x) => x.c);
      ways = helpful.map(({ p, hits }) => ({
        text: `${p.lead} ${hits.gesamt === 1 ? 'wäre es' : 'wären es'} ${zahl(hits.gesamt)} Empfänger.`,
        button: p.button,
        run: p.run,
      }));
      if (contradiction) cause = `Niemand hat ${listed(tagNames.map((n) => quoted(n!)))} zugleich.`;
      else if (active.length + (text ? 1 : 0) > 1) {
        cause = explain(
          counted.filter((c) => c.hits.gesamt > 0 && c.p.removes !== undefined).map((c) => c.p.removes!),
          active,
          text,
        );
      } else cause = '';
      loaded = true;
    })();
    return () => {
      cancelled = true;
    };
  });
</script>

{#if loaded && (ways.length || cause || restrictions > 1)}
  <div class="mt-4 grid gap-4">
    {#if cause}<p class="m-0 font-medium text-foreground">{cause}</p>{/if}
    <ul class="m-0 grid list-none gap-4 p-0">
      {#each ways as way, i (way.button)}
        <li>
          <p class="m-0">{way.text}</p>
          <Button variant={i === 0 ? 'default' : 'outline'} class="mt-1.5" data-testid={i === 0 ? 'main-action' : undefined} onclick={way.run}>{way.button}</Button>
        </li>
      {/each}
      {#if restrictions > 1}
        <li>
          <!-- With steps above, the reset is a quiet link; without any step it is the main action. -->
          <Button variant={ways.length ? 'link' : 'default'} class={ways.length ? 'h-auto p-0 underline' : ''} data-testid={ways.length ? undefined : 'main-action'} onclick={reset}>{resetLabel}</Button>
        </li>
      {/if}
    </ul>
  </div>
{/if}
