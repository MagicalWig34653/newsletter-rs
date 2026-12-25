<script lang="ts">
  // Overview "Einfach": the numbers as whole sentences, no tiles and no charts (card 52DE217A).
  import { Button } from '$lib/components/ui/button';
  import { app, href } from './api.svelte';
  import Laden from './Laden.svelte';
  import { count } from './statistics.svelte';

  type Data = {
    angemeldet: number;
    unbestaetigt: number;
    abgemeldet: number;
    new_subscribers_30d: number;
    letzter_versand: { id: number; betreff: string; status: string; gesendet: number; offen: number; fehlgeschlagen: number; unsubscribed: number } | null;
  };
  let { data }: { data: Data | null } = $props();
</script>

{#if !data}
  <Laden form="liste" rows={2} />
{:else}
  {@const z = data}
  {@const fresh = data.new_subscribers_30d}
  {@const l = data.letzter_versand}
  <div class="grid gap-4" data-testid="simple-overview">
    <section class="grid gap-2 rounded-xl border p-5">
      {#if z.angemeldet === 0}
        <p class="m-0 text-lg">Noch bekommt niemand den Newsletter.</p>
        <p class="m-0 text-sm">Sobald sich jemand anmeldet, steht hier, wie viele es sind.</p>
        <div><Button class="mt-2" variant="outline" href={href('/forms')}>Code für Ihre Website ansehen</Button></div>
      {:else}
        <p class="m-0 text-lg"><strong>{count(z.angemeldet)}</strong> {z.angemeldet === 1 ? 'Person bekommt' : 'Personen bekommen'} den Newsletter.</p>
        <p class="m-0 text-sm">In den letzten 30 Tagen {fresh === 0 ? 'ist niemand dazugekommen' : fresh === 1 ? 'ist 1 dazugekommen' : `sind ${count(fresh)} dazugekommen`}.</p>
        <p class="m-0 text-sm text-muted-foreground">{count(z.unbestaetigt)} {z.unbestaetigt === 1 ? 'hat die' : 'haben ihre'} Anmeldung noch nicht bestätigt. {count(z.abgemeldet)} {z.abgemeldet === 1 ? 'hat' : 'haben'} sich abgemeldet.</p>
      {/if}
    </section>
    {#if l}
      <section class="grid gap-1.5 rounded-xl border p-5" aria-labelledby="simple-last-send">
        <p class="m-0 text-sm text-muted-foreground" id="simple-last-send">Letzter Versand</p>
        <h2 class="m-0 text-base break-words">{l.betreff}</h2>
        <p class="m-0 text-sm">
          {#if l.status === 'done'}
            Bei {count(l.gesendet)} {l.gesendet === 1 ? 'Person' : 'Personen'} angekommen{l.fehlgeschlagen ? `, bei ${count(l.fehlgeschlagen)} nicht` : ''}. {l.unsubscribed === 0 ? 'Danach hat sich niemand abgemeldet.' : `${count(l.unsubscribed)} ${l.unsubscribed === 1 ? 'hat' : 'haben'} sich danach abgemeldet.`}
          {:else}
            {l.status === 'paused' ? 'Angehalten.' : 'Wird gerade verschickt.'} {count(l.gesendet)} von {count(l.gesendet + l.offen + l.fehlgeschlagen)} sind verschickt.
          {/if}
        </p>
        {#if app.darf('versand.lesen')}<p class="m-0 text-sm"><a class="quiet-link inline-flex min-h-11 items-center font-semibold" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a></p>{/if}
      </section>
    {/if}
  </div>
{/if}
