<script lang="ts">
  import type { AudienceTag } from '../audience';
  import { onMount } from 'svelte';
  import { anfrage, app, datum, href, shortMoment, zahl } from '../api.svelte';
  import { Button } from '$lib/components/ui/button';
  import Envelope from '../Envelope.svelte';
  import CampaignStatus from '../CampaignStatus.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import ListFilter from '../ListFilter.svelte';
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

<Kopf titel="Versände" />

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if liste?.length === 0}
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0">Noch kein Newsletter gesendet. Gesendet wird aus einem Entwurf.</p>
      <Button class="mt-3 max-lg:h-11" href={href('/drafts')}>Zu den Entwürfen</Button>
    </div>
  {:else}
    <ListFilter list="sends" data={liste} placeholder="envelopes">
      {#snippet children(keep)}
    {#if !liste}
    <Laden form="envelopes" />
    {:else}
    <ul class="m-0 grid list-none grid-cols-1 gap-3 p-0 sm:grid-cols-2 xl:grid-cols-3">
      {#each liste!.filter((v) => keep(v.id)) as v (v.id)}
        <li class="list-row flex rounded-xl border p-2">
          <a class="flex min-w-0 flex-1 flex-col gap-2 rounded-xl" href={href(`/campaigns/${v.id}`)}>
            <Envelope live posted={v.status === 'done'} subject={v.betreff} {sender} stamp={v.id} share={share(v)} />
            <span class="flex flex-col gap-1 px-2 pb-1">
              <span class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-sm">
                  {datum(v.fertig ?? v.freigegeben)} · {zahl(v.zugestellt ?? 0)} von {zahl(v.empfaenger ?? 0)} zugestellt
                </span>
                <span data-testid="zustand" class="min-h-6">
                  <CampaignStatus status={v.status} word={v.scheduled_at && v.status === 'approved' ? `geplant für ${shortMoment(v.scheduled_at)}` : v.zustand} sent={v.zugestellt} failed={v.gescheitert} />
                </span>
              </span>
              {#if v.tags.length || (v.gescheitert ?? 0) > 0 || (v.status === 'paused' && (v.offen ?? 0) > 0)}
                <span class="text-sm">
                  {#if v.tags.length}{v.tags_label}{/if}
                  {#if (v.gescheitert ?? 0) > 0}
                    {#if v.tags.length}·{/if} <span class="font-semibold text-destructive">{zahl(v.gescheitert ?? 0)} gescheitert</span>
                  {/if}
                  {#if v.status === 'paused' && (v.offen ?? 0) > 0}
                    {#if v.tags.length || (v.gescheitert ?? 0) > 0}·{/if} noch {zahl(v.offen ?? 0)} offen
                  {/if}
                </span>
              {/if}
            </span>
          </a>
        </li>
      {/each}
    </ul>
    {/if}
      {/snippet}
    </ListFilter>
  {/if}
</div>
