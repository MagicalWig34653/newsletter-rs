<script lang="ts">
  // The tiles of the catalogue that are not part of the standard: running send, drafts, log and domains. Numbers come
  // from the endpoints the pages themselves use.
  import { onMount } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { anfrage, app, href, shortMoment, zahl } from './api.svelte';
  import SenderStatus from './SenderStatus.svelte';
  import CampaignStatus from './CampaignStatus.svelte';
  import type { Sender } from './senders';

  type Send = { id: number; betreff: string; status: string; gesendet: number; offen: number; fehlgeschlagen: number };
  type Entry = { id: number; at: string; name: string; text: string };

  let {
    id,
    send = null,
    drafts = { total: 0, ready: 0 },
    changed,
  }: {
    id: 'running_send' | 'drafts' | 'log' | 'domains';
    /** The latest approved send of the overview. */
    send?: Send | null;
    drafts?: { total: number; ready: number };
    /** A send was paused; the page loads its numbers again. */
    changed: () => unknown;
  } = $props();

  const running = $derived(send && send.offen > 0 && ['approved', 'sending', 'paused'].includes(send.status) ? send : null);
  let busy = $state(false);
  let error = $state('');
  async function pause(campaign: number) {
    busy = true;
    error = '';
    const r = await anfrage('POST', `campaigns/${campaign}/pause`);
    busy = false;
    if (r.status === 200) await changed();
    else error = r.fehler ?? '';
  }

  let entries = $state<Entry[] | null>(null);
  let senders = $state<Sender[] | null>(null);
  let failed = $state(false);
  async function load() {
    failed = false;
    if (id === 'log') {
      const r = await anfrage<{ entries: Entry[] }>('GET', 'audit-log');
      if (r.status === 200) entries = r.daten.entries.slice(0, 4);
      else failed = true;
    } else if (id === 'domains') {
      const r = await anfrage<{ senders: Sender[] }>('GET', 'senders');
      // One line per domain of the senders this newsletter uses.
      if (r.status === 200) senders = [...new Map(r.daten.senders.filter((s) => s.used_here).map((s) => [s.domain, s])).values()];
      else failed = true;
    }
  }
  onMount(() => void load());
  const titles = { running_send: 'Laufender Versand', drafts: 'Entwürfe in Arbeit', log: 'Neueste Einträge im Protokoll', domains: 'Stand der Domains' };
</script>

<section class="flex min-w-0 flex-col gap-1 rounded-xl border bg-card px-[18px] py-[15px] dark:border-transparent" aria-labelledby="tile-title-{id}" data-testid="tile-{id}">
  <h2 id="tile-title-{id}" class="m-0 font-sans text-[15px] font-normal text-muted-foreground">{titles[id]}</h2>
  {#if failed}
    <p class="m-0 text-sm" role="alert">Konnte nicht geladen werden.</p>
    <button type="button" class="quiet-link self-start" onclick={load}>Erneut versuchen</button>
  {:else if id === 'running_send'}
    {#if running}
      {@const total = running.gesendet + running.offen + running.fehlgeschlagen}
      <p class="m-0 font-semibold [overflow-wrap:anywhere]">{running.betreff}</p>
      <p class="m-0 text-sm text-muted-foreground">
        <CampaignStatus status={running.status} word={running.status === 'paused' ? 'angehalten' : running.status === 'sending' ? 'im Versand' : 'Versand beginnt'} /> ·
        <span class="font-bold text-key-small">{zahl(running.gesendet + running.fehlgeschlagen)}</span> von {zahl(total)} verschickt
        <span class="progress mt-1" style:--share="{((running.gesendet + running.fehlgeschlagen) / total) * 100}%"></span>
      </p>
      <p class="m-0 mt-1 flex flex-wrap items-center gap-3">
        {#if running.status !== 'paused' && app.darf('versand.freigeben')}
          <Button variant="outline" size="sm" class="pointer-coarse:h-11" disabled={busy} onclick={() => pause(running.id)}>Anhalten</Button>
        {/if}
        <a class="quiet-link" href={href(`/campaigns/${running.id}`)}>Ansehen</a>
      </p>
      {#if error}<p class="m-0 text-sm text-destructive" role="alert">{error}</p>{/if}
    {:else}
      <p class="m-0 text-muted-foreground">Gerade wird nichts verschickt.</p>
    {/if}
  {:else if id === 'drafts'}
    <b class="figure text-[38px]">{zahl(drafts.total)}</b>
    <p class="m-0 text-sm text-muted-foreground">{zahl(drafts.ready)} bereit zur Freigabe</p>
    <a class="quiet-link self-start" href={href('/drafts')}>Zu den Entwürfen</a>
  {:else if id === 'log'}
    {#if !entries}
      <Skeleton class="h-24 w-full" />
    {:else}
      <ul class="m-0 flex list-none flex-col gap-1.5 p-0 text-sm">
        {#each entries as e (e.id)}
          <li class="[overflow-wrap:anywhere]"><strong class="font-semibold">{e.name}</strong>: {e.text} <span class="text-muted-foreground">· {shortMoment(e.at)}</span></li>
        {:else}
          <li class="text-muted-foreground">Noch keine Einträge.</li>
        {/each}
      </ul>
      <a class="quiet-link self-start" href={href('/audit-log')}>Zum Protokoll</a>
    {/if}
  {:else if !senders}
    <Skeleton class="h-10 w-full" />
  {:else}
    {#each senders as s (s.domain)}
      <SenderStatus status={s.status} domain={s.domain} />
    {:else}
      <p class="m-0 text-muted-foreground">Noch kein Absender gewählt.</p>
    {/each}
    <a class="quiet-link self-start" href={href('/senders')}>Zu den Absendern</a>
  {/if}
</section>
