<script lang="ts">
  import { Input } from '$lib/components/ui/input';
  import { app, href, oderStrich } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import { categoryForm } from './form.svelte';
  import type { Data } from './model';
  import SaveBar from './SaveBar.svelte';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const form = categoryForm(
    () => ({ rueckmeldung_an: String(d.eigene?.rueckmeldung_an ?? ''), pruefadressen: String(d.eigene?.pruefadressen ?? '') }),
    () => reload(),
  );
  const f = form.values;
  const reports = $derived(d.rueckmeldung_an === 0 ? 'aus' : `an ${d.rueckmeldung_an} ${d.rueckmeldung_an === 1 ? 'Adresse' : 'Adressen'}`);
</script>

<section class="grid grid-cols-1 gap-4 rounded-xl border p-5" aria-labelledby="grenzen">
  <h2 id="grenzen" class="m-0 text-base">Versand</h2>
  <dl class="m-0 grid grid-cols-1 gap-1 text-sm [&>dd]:m-0 [&>dd]:mb-3">
    <dt id="absender" class="text-muted-foreground">Absender</dt>
    <dd><span class="block truncate" title={d.absender}><span class="laden-wert">{oderStrich(d.absender)}</span></span>
      <span class="block text-xs text-muted-foreground">Postfach und Grenzen stehen je Mailserver{#if app.darf('mailserver.verwalten')}: <a class="underline underline-offset-2" href={href('/mail-servers')}>zu den Mailservern</a>{:else}{' '}unter „Mailserver“ (dafür braucht es das Recht, Mailserver einzurichten){/if}. Zugangsdaten erscheinen hier nie.</span></dd>
    <dt class="text-muted-foreground">Zustellversuche je Mail</dt><dd><span class="laden-wert">{d.versuche}</span></dd>
  </dl>
  {#if d.eigene}
    <form class="grid gap-4" onsubmit={form.save} novalidate>
      <Feld id="rueckmeldung" titel="Bericht nach dem Versand an" hinweis="Mehrere Adressen mit Komma trennen. Leer: kein Bericht per E-Mail; unter „Versände“ steht er immer." fehler={form.error('Bericht')}>
        <Input id="rueckmeldung" autocomplete="off" bind:value={f.rueckmeldung_an} />
      </Feld>
      <Feld id="pruefadressen" titel="Test-Mails des Assistenten an" hinweis="Nur an diese Adressen darf der Assistent Test-Mails schicken." fehler={form.error('Test')}>
        <Input id="pruefadressen" autocomplete="off" bind:value={f.pruefadressen} />
      </Feld>
      <SaveBar {form} fields={['Bericht', 'Test']} />
    </form>
  {:else}
    <dl class="m-0 text-sm [&>dd]:m-0">
      <dt class="text-muted-foreground">Bericht per E-Mail nach dem Versand</dt><dd><span class="laden-wert">{reports}</span><span class="block text-xs text-muted-foreground">Die Berichte stehen immer auch unter „Versände“.</span></dd>
    </dl>
  {/if}
</section>
