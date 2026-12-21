<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { anfrage, zahl } from './api.svelte';
  import { kindKeys, type Values } from './filter-kinds';

  let {
    values,
    search,
    remove,
    clearSearch,
  }: { values: Values; search: string; remove: (keys: string[]) => void; clearSearch: () => void } = $props();

  type Way = { text: string; button: string; run: () => void };
  let ways = $state<Way[]>([]);

  // For every active restriction: how many recipients would there be without it?
  $effect(() => {
    const current = { ...values };
    const text = search;
    let cancelled = false;
    const probes: { text: string; button: string; params: Values; run: () => void }[] = [];
    for (const [kind, keys] of Object.entries(kindKeys)) {
      if (!keys.some((k) => current[k])) continue;
      const params = { ...current };
      for (const k of keys) delete params[k];
      probes.push({
        text: `den Filter „${kind}“`,
        button: `Filter „${kind}“ entfernen`,
        params: { ...params, ...(text ? { search: text } : {}) },
        run: () => remove(keys),
      });
    }
    if (text) probes.push({ text: `die Suche „${text}“`, button: 'Suche entfernen', params: current, run: clearSearch });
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
          text: `Ohne ${p.text} ${total === 1 ? 'wäre es' : 'wären es'} ${zahl(total)} Empfänger.`,
          button: p.button,
          run: p.run,
        }));
    })();
    return () => {
      cancelled = true;
    };
  });
</script>

{#if ways.length}
  <ul class="m-0 mt-4 grid list-none gap-3 p-0">
    {#each ways as way (way.button)}
      <li>
        <p class="m-0">{way.text}</p>
        <Button variant="outline" class="mt-1.5" onclick={way.run}>{way.button}</Button>
      </li>
    {/each}
  </ul>
{/if}
