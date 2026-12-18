<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { anfrage, geheZu, href } from '../api.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  // Alte Adresse /versaende[/<id>] (vor der Trennung in Entwürfe und Versände): führt zum Entwurf oder zum Bericht.
  let { id }: { id: string | undefined } = $props();
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);

  async function laden() {
    fehler = null;
    if (!id) return geheZu('/campaigns', true);
    if (id === 'neu') return geheZu('/drafts/neu', true);
    const r = await anfrage<{ versand: { status: string } }>('GET', `versaende/${encodeURIComponent(id)}`);
    if (r.status === 200) geheZu(`/${r.daten.versand.status === 'draft' ? 'drafts' : 'campaigns'}/${id}`, true);
    else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Newsletter gibt es nicht.' : r.fehler;
    }
  }
  onMount(laden);
</script>

{#if fehler}
  <a class="mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/campaigns')}><ArrowLeft size={16} aria-hidden="true" />Alle Versände</a>
  <Ladefehler text={fehler} erneut={laden} endgueltig={nichtDa} />
{:else}
  <Laden />
{/if}
