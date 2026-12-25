<script lang="ts">
  import type { AudienceTag } from '../audience';
  import { onMount } from 'svelte';
  import { anfrage, app, href, shortMoment, zahl, zeit } from '../api.svelte';
  import Envelope from '../Envelope.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import { Skeleton } from '$lib/components/ui/skeleton';

  type V = { id: number; betreff: string; status: string; zustand: string; freigegeben: string | null; fertig: string | null; empfaenger?: number; zugestellt?: number; gescheitert?: number; offen?: number; tags: AudienceTag[]; tags_label: string | null; scheduled_at: string | null };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: V[] }>('GET', 'campaigns');
    if (r.status !== 200) return void (fehler = r.fehler);
    // Nur Freigegebenes (läuft, angehalten, fertig), das zuletzt Freigegebene zuerst.
    liste = r.daten.versaende
      .filter((v) => v.status !== 'draft')
      .sort((a, b) => (b.freigegeben ?? '').localeCompare(a.freigegeben ?? '') || b.id - a.id);
  }
  onMount(laden);

  // An installation nobody has named yet is called "Standard"; that is no sender.
  const sender = $derived(app.sitzung?.mandant.name === 'Standard' ? '' : app.sitzung?.mandant.name);
  // How far a send that is not finished has got, in percent; a finished one has no bar.
  const share = (v: V) => (v.status === 'done' || !v.empfaenger ? undefined : Math.round(((v.empfaenger - (v.offen ?? 0)) / v.empfaenger) * 100));
</script>

<Kopf titel="Versände" text="Was geplant ist, gerade rausgeht oder verschickt wurde, das Neueste zuerst. Ein Klick öffnet den Bericht." />

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !liste}
    <!-- Laid out like a sent campaign, so its tile has the height of the one that arrives. -->
    <Laden form="envelopes">
      <ul class="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2 xl:grid-cols-3">
        {#each { length: 4 }, i (i)}
          <li class="flex flex-col gap-2 rounded-xl border p-2">
            <Skeleton class="aspect-[2.1] w-full sm:aspect-[1.55]" />
            <span class="flex flex-col gap-1 px-2 pb-1">
              <span class="flex flex-wrap items-center justify-between gap-2">
                <span class="inline-flex h-6 items-center rounded-sm border px-2 text-xs font-medium whitespace-nowrap"><span class="laden-wert">fertig verschickt</span></span>
                <span class="text-xs"><span class="laden-wert">Freigegeben {zeit('2026-01-01T10:00:00Z')}</span></span>
              </span>
              <span class="text-xs"><span class="laden-wert">Fertig {zeit('2026-01-01T10:00:00Z')}</span></span>
              <span class="text-sm"><span class="laden-wert">120 Empfänger · 120 zugestellt</span></span>
            </span>
          </li>
        {/each}
      </ul>
    </Laden>
  {:else if liste.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      Noch nichts verschickt. Ein Newsletter erscheint hier, sobald er freigegeben ist. Geschrieben wird unter <a class="font-medium underline underline-offset-4" href={href('/drafts')}>Entwürfe</a>.
    </div>
  {:else}
    <ul class="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2 xl:grid-cols-3">
      {#each liste as v (v.id)}
        <li class="list-row flex rounded-xl border p-2">
          <a class="flex min-w-0 flex-1 flex-col gap-2 rounded-xl" href={href(`/campaigns/${v.id}`)}>
            <Envelope live posted={v.status === 'done'} subject={v.betreff} {sender} stamp={v.id} share={share(v)} />
            <span class="flex flex-col gap-1 px-2 pb-1">
              <span class="flex flex-wrap items-center justify-between gap-2">
                <span data-testid="zustand" class="inline-flex h-6 items-center rounded-sm border bg-muted px-2 text-xs font-medium whitespace-nowrap">{v.scheduled_at && v.status === 'approved' ? `geplant für ${shortMoment(v.scheduled_at)}` : v.zustand}</span>
                <span class="text-xs text-muted-foreground">Freigegeben {zeit(v.freigegeben)}</span>
              </span>
              {#if v.fertig}<span class="text-xs text-muted-foreground">Fertig {zeit(v.fertig)}</span>{/if}
              <span class="text-sm">
                {#if v.tags.length}{v.tags_label} ·{' '}{/if}{zahl(v.empfaenger ?? 0)} Empfänger · {zahl(v.zugestellt ?? 0)} zugestellt
                {#if (v.gescheitert ?? 0) > 0}
                  · <span class="font-semibold text-destructive">{zahl(v.gescheitert ?? 0)} gescheitert</span>
                {/if}
                {#if v.status === 'paused' && (v.offen ?? 0) > 0}
                  · noch {zahl(v.offen ?? 0)} offen
                {/if}
              </span>
            </span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
</div>
