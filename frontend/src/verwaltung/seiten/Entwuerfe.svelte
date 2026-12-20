<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, datum, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  type V = { id: number; betreff: string; status: string; angelegt: string };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: V[] }>('GET', 'versaende');
    // Nur was noch nicht freigegeben ist; neueste zuerst (die Liste kommt so vom Server).
    if (r.status === 200) liste = r.daten.versaende.filter((v) => v.status === 'draft');
    else fehler = r.fehler;
  }
  onMount(laden);
</script>

<Kopf titel="Entwürfe" text="Newsletter schreiben, in der Vorschau ansehen, Test-Mail schicken und freigeben. Nach der Freigabe steht er unter „Versände“.">
  {#snippet aktionen()}
    {#if app.darf('versand.bearbeiten')}
      <Button href={href('/drafts/neu')}><Plus size={16} aria-hidden="true" />Neuer Entwurf</Button>
    {/if}
  {/snippet}
</Kopf>

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !liste}
    <Laden />
  {:else if liste.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      Noch keine Entwürfe. {#if app.darf('versand.bearbeiten')}Mit „Neuer Entwurf“ beginnt der nächste Newsletter.{' '}{/if}Schon verschickte Newsletter stehen unter <a class="font-medium underline underline-offset-4" href={href('/campaigns')}>Versände</a>.
    </div>
  {:else}
    <ul class="m-0 flex list-none flex-col gap-2 p-0">
      {#each liste as v (v.id)}
        <li>
          <a class="flex flex-col gap-2 rounded-xl border p-4 hover:bg-muted sm:flex-row sm:items-center sm:justify-between" href={href(`/drafts/${v.id}`)}>
            <span class="min-w-0">
              <span class="block truncate font-medium">{v.betreff}</span>
              <span class="block text-xs text-muted-foreground">Angelegt {datum(v.angelegt)}</span>
            </span>
            <span class="inline-flex h-6 w-fit items-center rounded-full border px-2 text-xs font-medium whitespace-nowrap text-muted-foreground">Entwurf</span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
</div>
