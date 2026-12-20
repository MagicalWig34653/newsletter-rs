<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  let { newsletters, saved }: { newsletters: { id: number; name: string }[]; saved: () => Promise<void> } = $props();

  // Only what was typed; everything else follows the stored name.
  let typed = $state<Record<number, string>>({});
  let message = $state<{ id: number; art: 'ok' | 'fehler'; text: string } | null>(null);
  let busy = $state(false);

  async function save(e: SubmitEvent, id: number) {
    e.preventDefault();
    busy = true;
    message = null;
    const name = (typed[id] ?? '').trim();
    const r = await anfrage('POST', `newsletter/${id}/name`, { name });
    if (r.status === 200) {
      await saved();
      delete typed[id];
      message = { id, art: 'ok', text: `Der Newsletter heißt jetzt „${name}“.` };
    } else message = { id, art: 'fehler', text: r.fehler ?? 'Das Speichern ist fehlgeschlagen.' };
    busy = false;
  }
</script>

<section class="grid content-start gap-4 rounded-xl border p-5 lg:col-span-2" aria-labelledby="newsletter-names">
  <div>
    <h2 id="newsletter-names" class="text-base">{newsletters.length === 1 ? 'Name des Newsletters' : 'Namen der Newsletter'}</h2>
    <p class="m-0 text-sm text-muted-foreground">Unter diesem Namen steht er in der Verwaltung und auf den Seiten für Leserinnen und Leser.</p>
  </div>
  {#each newsletters as n (n.id)}
    <form class="grid gap-2" onsubmit={(e) => save(e, n.id)} novalidate>
      <Feld id="newsletter-name-{n.id}" titel={newsletters.length === 1 ? 'Name' : `Newsletter „${n.name}“`}>
        <div class="flex flex-wrap items-center gap-2">
          <Input id="newsletter-name-{n.id}" class="min-w-0 flex-1 basis-48" autocomplete="off" value={typed[n.id] ?? n.name} oninput={(e) => (typed[n.id] = e.currentTarget.value)} />
          <Button type="submit" variant="outline" disabled={busy || !typed[n.id]?.trim() || typed[n.id].trim() === n.name}>Umbenennen</Button>
        </div>
      </Feld>
      {#if message?.id === n.id}<Meldung art={message.art}>{message.text}</Meldung>{/if}
    </form>
  {/each}
</section>
