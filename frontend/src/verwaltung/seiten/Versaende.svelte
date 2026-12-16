<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage, href, zahl, zeit } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  type V = { id: number; betreff: string; status: string; zustand: string; freigegeben: string | null; fertig: string | null; empfaenger?: number; zugestellt?: number; gescheitert?: number };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: V[] }>('GET', 'versaende');
    if (r.status !== 200) return void (fehler = r.fehler);
    // Nur Freigegebenes (läuft, angehalten, fertig), das zuletzt Freigegebene zuerst.
    liste = r.daten.versaende
      .filter((v) => v.status !== 'draft')
      .sort((a, b) => (b.freigegeben ?? '').localeCompare(a.freigegeben ?? '') || b.id - a.id);
  }
  onMount(laden);

  const stil: Record<string, string> = {
    approved: 'border-brand/40 text-brand',
    sending: 'border-brand/40 bg-brand-soft text-brand',
    paused: 'border-warn/40 bg-warn-soft text-warn',
    done: 'border-ok/40 text-ok',
  };
</script>

<Kopf titel="Versände" text="Was verschickt wurde oder gerade rausgeht, das Neueste zuerst. Ein Klick öffnet den Bericht." />

{#if fehler}
  <Ladefehler text={fehler} erneut={laden} />
{:else if !liste}
  <Laden />
{:else if liste.length === 0}
  <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
    Noch nichts verschickt. Ein Newsletter erscheint hier, sobald er freigegeben ist. Geschrieben wird unter <a class="font-medium underline underline-offset-4" href={href('/drafts')}>Entwürfe</a>.
  </div>
{:else}
  <ul class="m-0 flex list-none flex-col gap-2 p-0">
    {#each liste as v (v.id)}
      <li>
        <a class="flex flex-col gap-2 rounded-xl border p-4 hover:bg-muted sm:flex-row sm:items-center sm:justify-between" href={href(`/campaigns/${v.id}`)}>
          <span class="min-w-0">
            <span class="block truncate font-medium">{v.betreff}</span>
            <span class="block text-xs text-muted-foreground">Freigegeben {zeit(v.freigegeben)}{v.fertig ? ` · fertig ${zeit(v.fertig)}` : ''}</span>
            <span class="mt-1 block text-sm">
              {zahl(v.empfaenger ?? 0)} Empfänger · {zahl(v.zugestellt ?? 0)} zugestellt ·
              <span class={(v.gescheitert ?? 0) > 0 ? 'font-medium text-warn' : ''}>{zahl(v.gescheitert ?? 0)} gescheitert</span>
            </span>
          </span>
          <span class="inline-flex h-6 w-fit items-center rounded-full border px-2 text-xs font-medium whitespace-nowrap {stil[v.status] ?? ''}">{v.zustand}</span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
