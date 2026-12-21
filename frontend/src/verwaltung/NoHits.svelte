<script lang="ts">
  // The next steps when nothing matches. Every step is counted first: only steps that bring recipients back are
  // offered, each with its number, so no step ends at zero again and the cause is the restriction that is named.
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

  type Way = { text: string; button: string; run: () => void };
  type Probe = { lead: string; button: string; params: Values; run: () => void };
  let ways = $state<Way[]>([]);
  let loaded = $state(false);
  // A reset only differs from a single step when at least two things are active.
  const restrictions = $derived(Object.values(kindKeys).filter((keys) => keys.some((k) => values[k])).length + (search ? 1 : 0));

  $effect(() => {
    const current = { ...values };
    const text = search;
    let cancelled = false;
    loaded = false;
    const withSearch = (params: Values): Values => ({ ...params, ...(text ? { search: text } : {}) });
    const probes: Probe[] = [];
    // „Muss alle haben“ with several tags: let one of them be enough. Not offered when the bucket „mindestens
    // einen“ is already filled, because the two would be merged and the person's own condition would be lost.
    if (current.tags_all?.includes(',') && !current.tags_any) {
      const { tags_all, ...rest } = current;
      probes.push({
        lead: 'Wenn ein passender Tag reicht,',
        button: 'Ein passender Tag reicht',
        params: withSearch({ ...rest, tags_any: tags_all }),
        run: () => apply({ ...rest, tags_any: tags_all }),
      });
    }
    for (const [kind, keys] of Object.entries(kindKeys)) {
      if (!keys.some((k) => current[k])) continue;
      const params = { ...current };
      for (const k of keys) delete params[k];
      probes.push({
        lead: `Ohne den Filter „${kind}“`,
        button: `Filter „${kind}“ entfernen`,
        params: withSearch(params),
        run: () => apply(params),
      });
    }
    if (text) probes.push({ lead: `Ohne die Suche „${text}“`, button: 'Suche entfernen', params: current, run: clearSearch });
    (async () => {
      const counted = await Promise.all(
        probes.map(async (p) => {
          const result = await anfrage<{ gesamt: number }>('GET', 'empfaenger?' + new URLSearchParams(p.params).toString());
          return { p, total: result.status === 200 ? result.daten.gesamt : 0 };
        }),
      );
      if (cancelled) return;
      ways = counted
        .filter((c) => c.total > 0)
        .map(({ p, total }) => ({
          text: `${p.lead} ${total === 1 ? 'wäre es' : 'wären es'} ${zahl(total)} Empfänger.`,
          button: p.button,
          run: p.run,
        }));
      loaded = true;
    })();
    return () => {
      cancelled = true;
    };
  });
</script>

{#if loaded && (ways.length || restrictions > 1)}
  <ul class="m-0 mt-4 grid list-none gap-4 p-0">
    {#each ways as way (way.button)}
      <li>
        <p class="m-0">{way.text}</p>
        <Button variant="outline" class="mt-1.5" onclick={way.run}>{way.button}</Button>
      </li>
    {/each}
    {#if restrictions > 1}
      <li><Button variant="outline" onclick={reset}>Suche und Filter zurücksetzen</Button></li>
    {/if}
  </ul>
{/if}
