<script lang="ts">
  // Overview "Einfach": six numbers as tiles and the last send in one sentence, no charts and no arranging
  // (card FBC41CA2). The tile itself is the one of "Ausführlich", handed in by the overview.
  import type { Snippet } from 'svelte';
  import { Mail } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { app, dayAndMonth, href } from './api.svelte';
  import { count } from './statistics.svelte';

  type Data = {
    angemeldet: number;
    unbestaetigt: number;
    abgemeldet: number;
    unzustellbar: number;
    total: number;
    new_subscribers_30d: number;
    new_since: string;
    letzter_versand: { id: number; betreff: string; status: string; freigegeben: string | null; gesendet: number; offen: number; fehlgeschlagen: number; unsubscribed: number } | null;
  };
  type Tile = Snippet<[title: string, value: number, text: string, query: string, mark: string, main?: boolean, muted?: boolean]>;
  let { data, tile }: { data: Data; tile: Tile } = $props();
  // No address at all yet: the zeros step back, the next step is stated below.
  const nobody = $derived(data.total === 0);
  const l = $derived(data.letzter_versand);
</script>

<div class="grid gap-3" data-testid="simple-overview">
  <div class="grid grid-cols-2 gap-3 sm:grid-cols-3">
    {@render tile('Empfänger', data.angemeldet, `${data.angemeldet === 1 ? 'bekommt' : 'bekommen'} den Newsletter`, '?statuses=on_list', 'subscribed', true, nobody)}
    {@render tile('Neu dabei', data.new_subscribers_30d, 'in den letzten 30 Tagen', `?joined_from=${data.new_since}`, 'joined', false, nobody)}
    {@render tile('Noch offen', data.unbestaetigt, `${data.unbestaetigt === 1 ? 'hat' : 'haben'} die Anmeldung nicht bestätigt`, '?status=unbestaetigt', 'pending', false, nobody)}
    {@render tile('Abgemeldet', data.abgemeldet, `${data.abgemeldet === 1 ? 'bekommt' : 'bekommen'} nichts mehr`, '?status=abgemeldet', 'unsubscribed', false, nobody)}
    {@render tile('Unzustellbar', data.unzustellbar, 'letzte Mail kam nicht an', '?status=unzustellbar', 'undeliverable', false, nobody)}
    {@render tile('Alle Adressen', data.total, 'auch offene und abgemeldete', '', 'everyone', false, nobody)}
  </div>
  <section class="flex flex-wrap items-start gap-x-3.5 gap-y-1 rounded-xl border bg-card p-4 dark:border-transparent" aria-labelledby="simple-last-send" data-testid="simple-last-send">
    <Mail size={22} class="mt-0.5 shrink-0 text-muted-foreground" aria-hidden="true" />
    <div class="min-w-0 flex-1 basis-3/4 sm:basis-0">
      <p class="m-0 text-sm text-muted-foreground" id="simple-last-send"><span class="laden-wert">Letzter Versand{l?.freigegeben ? `, ${dayAndMonth(l.freigegeben)}` : ''}</span></p>
      <h2 class="m-0 text-[17px] break-words"><span class="laden-wert">{l ? l.betreff : 'Noch kein Newsletter verschickt'}</span></h2>
      <p class="m-0 text-sm text-muted-foreground"><span class="laden-wert">
        {#if !l}
          Nach dem ersten Versand steht hier, wie viele ihn bekommen haben.
        {:else if l.status === 'done'}
          Bei {count(l.gesendet)} {l.gesendet === 1 ? 'Person' : 'Personen'} angekommen{l.fehlgeschlagen ? `, bei ${count(l.fehlgeschlagen)} nicht` : ''}. {l.unsubscribed === 0 ? 'Danach hat sich niemand abgemeldet.' : `${count(l.unsubscribed)} ${l.unsubscribed === 1 ? 'hat' : 'haben'} sich danach abgemeldet.`}
        {:else}
          {l.status === 'paused' ? 'Angehalten.' : 'Wird gerade verschickt.'} {count(l.gesendet)} von {count(l.gesendet + l.offen + l.fehlgeschlagen)} sind verschickt.
        {/if}
      </span></p>
    </div>
    {#if l && app.darf('versand.lesen')}<a class="laden-wert quiet-link ml-9 inline-flex min-h-11 shrink-0 items-center self-center font-semibold sm:ml-0" href={href(`/campaigns/${l.id}`)}>Bericht ansehen</a>{/if}
  </section>
  {#if nobody}
    <div><Button variant="outline" class="max-lg:h-11" href={href('/forms')}>Code für Ihre Website ansehen</Button></div>
  {/if}
</div>
