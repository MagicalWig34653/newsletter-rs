<script lang="ts">
  import { tagsLabel, type AudienceTag, type TagMatch } from '../audience';
  import { onMount } from 'svelte';
  import { anfrage, href, zahl, zeit } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  type V = { id: number; betreff: string; status: string; zustand: string; freigegeben: string | null; fertig: string | null; empfaenger?: number; handed_over?: number; gescheitert?: number; unklar?: number; offen?: number; tags: AudienceTag[]; tag_match: TagMatch | null };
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

<div class="page-scroll">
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
          <!-- Zustand rechts neben dem Betreff; am Handy laufen Datum und Zahlen darunter über die ganze Breite. -->
          <a class="grid grid-cols-[minmax(0,1fr)_auto] items-start gap-x-3 rounded-xl border p-4 hover:bg-muted sm:items-center" href={href(`/campaigns/${v.id}`)}>
            <span class="min-w-0 font-medium break-words sm:truncate">{v.betreff}</span>
            <span data-testid="zustand" class="inline-flex h-6 items-center rounded-full border px-2 text-xs font-medium whitespace-nowrap sm:row-span-3 {stil[v.status] ?? ''}">{v.zustand}</span>
            <span class="col-span-2 text-xs text-muted-foreground sm:col-span-1">Freigegeben {zeit(v.freigegeben)}{v.fertig ? ` · fertig ${zeit(v.fertig)}` : ''}</span>
            <span class="col-span-2 mt-1 text-sm sm:col-span-1">
              {#if v.tags.length}{tagsLabel(v.tags, v.tag_match)} ·{' '}{/if}{zahl(v.empfaenger ?? 0)} Empfänger · {zahl(v.handed_over ?? 0)} übergeben
              {#if (v.gescheitert ?? 0) > 0}
                · <span class="font-medium text-warn">{zahl(v.gescheitert ?? 0)} nicht angekommen</span>
              {/if}
              {#if (v.unklar ?? 0) > 0}
                · <span class="font-medium text-warn">{zahl(v.unklar ?? 0)} unklar</span>
              {/if}
              {#if v.status === 'paused' && (v.offen ?? 0) > 0}
                · noch {zahl(v.offen ?? 0)} offen
              {/if}
            </span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
</div>
