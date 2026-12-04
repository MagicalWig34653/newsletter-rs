<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, datum, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  type V = { id: number; betreff: string; status: string; zustand: string; angelegt: string; freigegeben: string | null; fertig: string | null };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  onMount(async () => {
    const r = await anfrage<{ versaende: V[] }>('GET', 'versaende');
    if (r.status === 200) liste = r.daten.versaende;
    else fehler = r.fehler;
  });

  const stil: Record<string, string> = {
    draft: 'text-muted-foreground',
    approved: 'border-brand/40 text-brand',
    sending: 'border-brand/40 bg-brand-soft text-brand',
    paused: 'border-warn/40 bg-warn-soft text-warn',
    done: 'border-ok/40 text-ok',
  };
</script>

<Kopf titel="Versände" text="Entwürfe schreiben, testen, freigeben und Berichte ansehen.">
  {#snippet aktionen()}
    {#if app.darf('versand.bearbeiten')}
      <Button href={href('/versaende/neu')}><Plus size={16} aria-hidden="true" />Neuer Entwurf</Button>
    {/if}
  {/snippet}
</Kopf>

{#if fehler}
  <Meldung>{fehler}</Meldung>
{:else if !liste}
  <Laden />
{:else if liste.length === 0}
  <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">Noch keine Versände. Ein neuer Entwurf ist der erste Schritt.</div>
{:else}
  <ul class="m-0 flex list-none flex-col gap-2 p-0">
    {#each liste as v (v.id)}
      <li>
        <a class="flex flex-col gap-2 rounded-xl border p-4 hover:bg-muted sm:flex-row sm:items-center sm:justify-between" href={href(`/versaende/${v.id}`)}>
          <span class="min-w-0">
            <span class="block truncate font-medium">{v.betreff}</span>
            <span class="block text-xs text-muted-foreground">
              Angelegt {datum(v.angelegt)}{v.freigegeben ? ` · freigegeben ${datum(v.freigegeben)}` : ''}{v.fertig ? ` · fertig ${datum(v.fertig)}` : ''}
            </span>
          </span>
          <span class="inline-flex h-6 w-fit items-center rounded-full border px-2 text-xs font-medium whitespace-nowrap {stil[v.status] ?? ''}">{v.zustand}</span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
