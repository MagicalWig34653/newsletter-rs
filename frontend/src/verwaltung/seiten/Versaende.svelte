<script lang="ts">
  import type { AudienceTag } from '../audience';
  import { onMount } from 'svelte';
  import { anfrage, app, href, shortMoment, zahl, zeit } from '../api.svelte';
  import Envelope from '../Envelope.svelte';
  import CampaignStatus from '../CampaignStatus.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import StatusLabel from '../StatusLabel.svelte';

  type V = { id: number; betreff: string; status: string; zustand: string; freigegeben: string | null; fertig: string | null; empfaenger?: number; zugestellt?: number; gescheitert?: number; offen?: number; tags: AudienceTag[]; tags_label: string | null; scheduled_at: string | null };
  let liste = $state<V[] | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ versaende: V[] }>('GET', 'campaigns');
    if (r.status !== 200) return void (fehler = r.fehler);
    // Only what is released (running, paused, finished), the most recently released first.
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
    <Laden form="envelopes" />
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
                <span data-testid="zustand" class="min-h-6">
                  <CampaignStatus status={v.status} word={v.scheduled_at && v.status === 'approved' ? `geplant für ${shortMoment(v.scheduled_at)}` : v.zustand} sent={v.zugestellt} failed={v.gescheitert} />
                </span>
                <span class="text-xs text-muted-foreground">Freigegeben {zeit(v.freigegeben)}</span>
              </span>
              {#if v.fertig}<span class="text-xs text-muted-foreground">Fertig {zeit(v.fertig)}</span>{/if}
              <span class="text-sm">
                {#if v.tags.length}{v.tags_label} ·{' '}{/if}{zahl(v.empfaenger ?? 0)} Empfänger · {zahl(v.zugestellt ?? 0)} zugestellt
                {#if (v.gescheitert ?? 0) > 0}
                  · <StatusLabel status="failed" word="{zahl(v.gescheitert ?? 0)} gescheitert" class="font-medium" />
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
