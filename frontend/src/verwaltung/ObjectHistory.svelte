<script lang="ts">
  import { anfrage, app, href, zeit } from './api.svelte';

  /**
   * "Zuletzt geändert von … · Verlauf ansehen" on the page of one object. The link opens the log, already filtered to
   * this object (no second list here); `back` and `backLabel` let the log lead back ("‹ Zurück zum Entwurf").
   */
  let { type, id, back, backLabel }: { type: string; id: number; back: string; backLabel: string } = $props();

  const may = $derived(app.darf('benutzer.verwalten'));
  let last = $state<{ who: string; at: string } | null>(null);

  $effect(() => {
    last = null;
    if (!may || !id) return;
    let current = true;
    void anfrage<{ who?: string; at?: string }>('GET', `audit-log/last?object_type=${type}&object_id=${id}`).then((r) => {
      if (current && r.status === 200 && r.daten?.who && r.daten.at) last = { who: r.daten.who, at: r.daten.at };
    });
    return () => (current = false);
  });

  const target = $derived(
    href(`/audit-log?${new URLSearchParams({ object_type: type, object_id: String(id), back, back_label: backLabel })}`),
  );
</script>

{#if may}
  <span class="text-muted-foreground" data-testid="object-history">
    {#if last}Zuletzt geändert von {last.who} · {zeit(last.at)}{' · '}{/if}<a class="underline underline-offset-2 hover:text-foreground" href={target}>Verlauf ansehen</a>
  </span>
{/if}
