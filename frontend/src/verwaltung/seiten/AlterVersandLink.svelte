<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { anfrage, geheZu, href } from '../api.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  // Alte Adresse /versaende[/<id>] (vor der Trennung in Entwürfe und Versände): führt zum Entwurf oder zum Bericht.
  let { id }: { id: string | undefined } = $props();
  let fehler = $state<string | null>(null);

  onMount(async () => {
    if (!id) return geheZu('/campaigns', true);
    if (id === 'neu') return geheZu('/drafts/neu', true);
    const r = await anfrage<{ versand: { status: string } }>('GET', `versaende/${encodeURIComponent(id)}`);
    if (r.status === 200) geheZu(`/${r.daten.versand.status === 'draft' ? 'drafts' : 'campaigns'}/${id}`, true);
    else fehler = r.status === 404 ? 'Diesen Newsletter gibt es nicht.' : r.fehler;
  });
</script>

{#if fehler}
  <a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/campaigns')}><ArrowLeft size={16} aria-hidden="true" />Alle Versände</a>
  <Meldung>{fehler}</Meldung>
{:else}
  <Laden />
{/if}
