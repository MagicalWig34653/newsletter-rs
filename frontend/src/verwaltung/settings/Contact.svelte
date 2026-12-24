<script lang="ts">
  import { Input } from '$lib/components/ui/input';
  import { fassung, oderStrich } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import { categoryForm } from './form.svelte';
  import type { Data } from './model';
  import SaveBar from './SaveBar.svelte';

  // Contact details in the footer of system mails and reader pages (API keys `contact_*`).
  const CONTACT = [
    ['contact_name', 'Name oder Einrichtung', 'text', 'organization'],
    ['contact_street', 'Straße und Hausnummer', 'text', 'street-address'],
    ['contact_city', 'PLZ und Ort', 'text', 'off'],
    ['contact_phone', 'Telefon', 'tel', 'tel'],
    ['contact_email', 'E-Mail', 'email', 'email'],
    ['contact_website', 'Website', 'url', 'url'],
  ] as const;

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const text = (key: string) => String(d.eigene?.[key] ?? '');
  const form = categoryForm(
    () => ({
      contact_name: text('contact_name'), contact_street: text('contact_street'), contact_city: text('contact_city'),
      contact_phone: text('contact_phone'), contact_email: text('contact_email'), contact_website: text('contact_website'),
      datenschutz_url: text('datenschutz_url'), impressum_url: text('impressum_url'),
    }),
    () => reload(),
  );
  const f = form.values;
  const lines = $derived(Object.values(d.kunde.contact ?? {}).filter(Boolean));
</script>

{#snippet consent()}
  <div id="consent" class="text-sm">
    <span class="block text-muted-foreground">Einwilligungstext</span>
    <span class="block break-words" data-testid="consent-text">{d.consent_text}</span>
    <span class="block text-xs text-muted-foreground">Steht neben dem Häkchen der Anmeldeseite. {fassung(d.einwilligung_version)}. Der Satz ist Teil des Programms und lässt sich nicht ändern. Jede Anmeldung speichert den Stand, dem zugestimmt wurde.</span>
  </div>
{/snippet}

<section class="grid gap-4 rounded-xl border p-5" aria-labelledby="contact">
  <div>
    <h2 id="contact" class="text-base">Kontaktdaten</h2>
    <p class="m-0 text-sm text-muted-foreground">Stehen mit den Links unten in den E-Mails zum Anmelden und Abmelden und auf den Seiten dazu. Alles freiwillig: Ein leeres Feld erscheint nicht.</p>
  </div>
  {#if d.eigene}
    <form class="grid gap-4" onsubmit={form.save} novalidate>
      <div class="grid gap-4 sm:grid-cols-2">
        {#each CONTACT as [key, title, type, complete] (key)}
          {@const problem = form.error(title)}
          <Feld id={key} titel={title} fehler={problem}>
            <Input id={key} {type} autocomplete={complete} placeholder={type === 'url' ? 'https://' : ''} bind:value={f[key]} aria-invalid={problem ? 'true' : undefined} />
          </Feld>
        {/each}
      </div>
      <Feld id="datenschutz" titel="Link zur Datenschutzerklärung" hinweis="Link unten auf der Anmeldeseite und den Seiten zum Bestätigen und Abmelden, außerdem im Code der Formulare ohne eigene Adresse (nach einer Änderung neu einsetzen). Leer: kein Link." fehler={form.error('Datenschutz')}>
        <Input id="datenschutz" type="url" autocomplete="off" placeholder="https://" bind:value={f.datenschutz_url} aria-invalid={form.error('Datenschutz') ? 'true' : undefined} />
      </Feld>
      <Feld id="impressum" titel="Link zum Impressum" hinweis="Steht an derselben Stelle. Leer: kein Link." fehler={form.error('Impressum')}>
        <Input id="impressum" type="url" autocomplete="off" placeholder="https://" bind:value={f.impressum_url} aria-invalid={form.error('Impressum') ? 'true' : undefined} />
      </Feld>
      {@render consent()}
      <SaveBar {form} />
    </form>
  {:else}
    <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr] [&>dd]:m-0 [&>dd]:[overflow-wrap:anywhere]">
      <dt class="text-muted-foreground">Kontaktdaten</dt><dd>{#each lines as line}<span class="block">{line}</span>{:else}{oderStrich('')}{/each}</dd>
      <dt class="text-muted-foreground">Datenschutzerklärung</dt><dd>{oderStrich(d.kunde.datenschutz_url ?? '')}</dd>
      <dt class="text-muted-foreground">Impressum</dt><dd>{oderStrich(d.kunde.impressum_url ?? '')}</dd>
    </dl>
    {@render consent()}
  {/if}
</section>
