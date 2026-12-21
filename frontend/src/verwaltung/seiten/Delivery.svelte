<script lang="ts">
  // Page „Zustellung“: what happened to the mails of one send and why some did not arrive (card FBE7AD78, package 1).
  // Only what the program knows: the outgoing mail server took the mail or refused it. Whether the handed-over mails
  // arrive is not visible yet, and the page says so.
  import { untrack } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import { anfrage, app, datum, geheZu, href, zahl } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  type Group = { key: string; heading: string; todo: string; count: number; addresses: string[]; more: number };
  type Summary = { total: number; handed_over: number; not_arrived: number; unclear: number; skipped: number; pending: number; groups: Group[] };
  type Send = { id: number; subject: string; status: string; approved_at: string | null };
  type Selected = Send & { summary: Summary };
  type Data = { sends: Send[]; selected: Selected | null };

  let data = $state<Data | null>(null);
  let error = $state<string | null>(null);
  let request = 0;

  /** The chosen send lives in the address, so a page can be linked and „Back“ works. */
  const campaign = $derived(new URLSearchParams(app.suche).get('campaign'));

  async function load() {
    const mine = ++request;
    error = null;
    const r = await anfrage<Data>('GET', campaign ? `delivery?campaign=${encodeURIComponent(campaign)}` : 'delivery');
    if (mine !== request) return;
    if (r.status === 200) data = r.daten;
    else {
      data = null;
      error = r.status === 404 ? 'Diesen Versand gibt es nicht, oder Sie dürfen ihn nicht sehen.' : r.fehler;
    }
  }
  $effect(() => {
    void app.suche;
    untrack(() => void load());
  });

  const EXAMPLE: Data = {
    sends: [{ id: 1, subject: 'Dezember-Brief', status: 'done', approved_at: '2026-12-17T08:00:00' }],
    selected: {
      id: 1, subject: 'Dezember-Brief', status: 'done', approved_at: '2026-12-17T08:00:00',
      summary: {
        total: 200, handed_over: 196, not_arrived: 4, unclear: 0, skipped: 0, pending: 0,
        groups: [
          { key: 'a', heading: 'Postfach gibt es nicht', todo: 'Die Person meldet sich mit der richtigen Adresse auf der Website neu an. Von Hand ändern lässt sich die Adresse nicht.', count: 2, addresses: ['anna@example.test', 'bernd@example.test'], more: 0 },
          { key: 'b', heading: 'Postfach ist voll', todo: 'Nichts. Der nächste Newsletter versucht es wieder.', count: 1, addresses: ['carla@example.test'], more: 0 },
        ],
      },
    },
  };

  const label = (s: Send) => `„${s.subject}“, ${datum(s.approved_at)}`;
  function choose(id: string) {
    geheZu(`/delivery?campaign=${encodeURIComponent(id)}`);
  }
</script>

{#snippet content(d: Data)}
  {@const sel = d.selected}
  {#if !sel}
    <div class="rounded-xl border border-dashed p-8 text-center">
      <h2 class="m-0 text-base font-semibold">Noch nichts verschickt</h2>
      <p class="mt-1 mb-4 text-sm text-muted-foreground">Nach dem ersten Versand steht hier, wie viele Mails an den Postausgang übergeben wurden und welche abgelehnt wurden.</p>
      <Button variant="outline" href={href('/drafts')}>Zu den Entwürfen</Button>
    </div>
  {:else}
    {@const s = sel.summary}
    <section class="rounded-xl border bg-card p-4 sm:p-5" aria-labelledby="delivery-result">
      <div class="flex flex-col gap-1">
        <label class="text-xs text-muted-foreground" for="delivery-send">Versand</label>
        <span class="laden-wert block rounded-lg">
        <select
          id="delivery-send"
          class="feld-auswahl h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30"
          value={String(sel.id)}
          onchange={(e) => choose(e.currentTarget.value)}
        >
          {#each d.sends as v (v.id)}<option value={String(v.id)}>{label(v)}</option>{/each}
          {#if !d.sends.some((v) => v.id === sel.id)}<option value={String(sel.id)}>{label(sel)}</option>{/if}
        </select>
        </span>
      </div>

      <h2 id="delivery-result" class="mt-4 mb-1 text-2xl font-semibold tracking-tight">
        <span class="laden-wert">{zahl(s.handed_over)} von {zahl(s.total)}</span> an den Postausgang übergeben
      </h2>
      <p class="m-0 text-muted-foreground">
        <span class="laden-wert">{zahl(s.not_arrived)} nicht angekommen · {zahl(s.unclear)} unklar · {zahl(s.skipped)} übersprungen · {zahl(s.pending)} noch offen</span>
      </p>
      <p class="mt-2 mb-0 text-sm text-muted-foreground">
        Übergeben heißt: Der Postausgang hat die Mail angenommen. Ob sie im Postfach der Person liegt, ist hier noch nicht zu sehen,
        denn die Fehlermeldungen der Mailserver (Rückläufer) werden noch nicht abgeholt.{#if s.groups.length > 0}{' '}Unten stehen die Ablehnungen, die schon beim Übergeben kamen.{/if}
      </p>
      <p class="mt-2 mb-0 text-sm"><a class="font-medium text-brand underline-offset-4 hover:underline" href={href(`/campaigns/${sel.id}`)}>Bericht des Versands ansehen</a></p>

      <h3 class="mt-6 mb-0 text-base font-semibold">Warum nicht?</h3>
      {#if s.groups.length === 0}
        <p class="mt-2 mb-0 text-sm" data-testid="no-refusals">
          {#if s.handed_over === 0 && s.pending > 0}
            Der Versand läuft noch. Bisher ist keine Mail übergeben, darum gibt es noch nichts zu melden.
          {:else if s.handed_over === 0}
            Es wurde keine Mail übergeben, und es gibt auch keine Ablehnung.
          {:else if s.pending > 0}
            Bisher keine Ablehnungen. Der Versand läuft noch, es können weitere kommen.
          {:else}
            Keine Ablehnungen: Der Postausgang hat jede Mail angenommen.
          {/if}
        </p>
      {:else}
        <ul class="m-0 mt-2 flex list-none flex-col divide-y p-0">
          {#each s.groups as g (g.key)}
            <li class="py-3" data-reason={g.key}>
              <p class="m-0 font-semibold"><span class="laden-wert">{zahl(g.count)} × {g.heading}</span></p>
              <p class="mt-1 mb-0 text-sm"><span class="font-semibold">Was tun?</span> <span class="laden-wert">{g.todo}</span></p>
              {#if g.addresses.length}
                <p class="mt-1 mb-0 text-sm break-all text-muted-foreground">
                  <span class="laden-wert">{g.addresses.join(', ')}{#if g.more > 0}{' '}und {zahl(g.more)} weitere{/if}</span>
                </p>
              {/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}
{/snippet}

<Kopf titel="Zustellung" text="Was ist angekommen, und warum der Rest nicht?" />

<div class="page-scroll">
  {#if error}
    {@const unknown = error.startsWith('Diesen Versand')}
    <Ladefehler text={error} erneut={load} endgueltig={unknown} />
    {#if unknown}
      <p class="mt-3"><Button variant="outline" href={href('/delivery')}>Neuesten Versand zeigen</Button></p>
    {/if}
  {:else if !data}
    <Laden form="liste" karten={0}>{@render content(EXAMPLE)}</Laden>
  {:else}
    {@render content(data)}
  {/if}
</div>
