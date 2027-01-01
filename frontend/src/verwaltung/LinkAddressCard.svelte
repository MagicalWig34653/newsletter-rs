<script lang="ts">
  // Card "Adresse in E-Mails" (card 9BE7E000): which address the links in mails to readers use.
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Download } from '@lucide/svelte';
  import { anfrage, href } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  export type LinkAddress = {
    mode: 'system' | 'subdomain' | 'website';
    host: string | null;
    url: string;
    system_url: string;
    system_host: string;
    earlier_hosts: string[];
    website_url: string | null;
    website_key: boolean;
  };

  /** `secondary`: the page has its main button already ("Domain hinzufügen"). */
  let { value, editable, saved, secondary = false }: { value: LinkAddress; editable: boolean; saved: () => Promise<void>; secondary?: boolean } = $props();

  // svelte-ignore state_referenced_locally
  let mode = $state<'system' | 'subdomain' | 'website'>(value.mode);
  // svelte-ignore state_referenced_locally
  let pageUrl = $state(value.website_url ?? '');
  let confirmKey = $state(false);
  // svelte-ignore state_referenced_locally
  let host = $state(value.host ?? '');
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'error'; text: string } | null>(null);
  /** A wrong entry is shown at its input, not at the end of the card. */
  let inputError = $state<{ field: string; text: string } | null>(null);
  const errorFor = (field: string) => (inputError?.field === field ? inputError.text : null);
  function reset() {
    message = null;
    inputError = null;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    running = true;
    reset();
    const r = await anfrage<{ field?: string }>('POST', 'link-address', { mode, host: host.trim(), url: pageUrl.trim() });
    running = false;
    if (r.status === 200) {
      message = {
        art: 'ok',
        text: mode === 'system' ? 'Gespeichert. Neue Mails verwenden die Adresse des Newsletter-Systems.' : 'Geprüft und gespeichert. Neue Mails verwenden diese Adresse.',
      };
      await saved();
    } else if (r.daten.field) inputError = { field: r.daten.field, text: r.fehler ?? '' };
    else message = { art: 'error', text: r.fehler ?? '' };
  }

  // The key file is offered once as a download; it is never shown again.
  async function newKey() {
    running = true;
    message = null;
    const r = await anfrage<{ key: string; file_name: string }>('POST', 'link-address/key', { replace: value.website_key });
    running = false;
    confirmKey = false;
    if (r.status !== 200) {
      message = { art: 'error', text: r.fehler ?? '' };
      return;
    }
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([r.daten.key], { type: 'text/plain' }));
    a.download = r.daten.file_name;
    a.click();
    URL.revokeObjectURL(a.href);
    message = { art: 'ok', text: 'Die Schlüsseldatei ist heruntergeladen. Legen Sie sie außerhalb des Web-Ordners ab und tragen Sie ihren Pfad in newsletter.php ein.' };
    await saved();
  }

  async function remove(h: string) {
    running = true;
    message = null;
    const r = await anfrage('POST', 'link-address/remove', { host: h });
    running = false;
    if (r.status === 200) {
      message = { art: 'ok', text: `${h} ist entfernt.` };
      await saved();
    } else message = { art: 'error', text: r.fehler ?? '' };
  }
</script>

<section class="grid gap-4 rounded-xl border p-4" aria-labelledby="link-address">
  <div>
    <h2 id="link-address" class="text-base">Adresse in E-Mails</h2>
    <p class="m-0 text-sm text-muted-foreground">Über diese Adresse laufen die Links zum Bestätigen und Abmelden in allen Mails an Ihre Leser. Ein Formular kann für seinen Bestätigungslink eine eigene Adresse haben (unter „Formulare“).</p>
  </div>
  <dl class="m-0 grid gap-1 text-sm sm:grid-cols-[12rem_1fr]">
    <dt class="text-muted-foreground">Gilt gerade</dt>
    <dd class="laden-wert m-0 [overflow-wrap:anywhere]">{value.url}</dd>
  </dl>
  {#if editable}
    <form class="grid gap-4" onsubmit={save} novalidate>
      <fieldset class="m-0 grid gap-2 border-0 p-0">
        <legend class="mb-1 text-sm font-medium">Weg</legend>
        <label class="flex items-start gap-2 text-sm">
          <input type="radio" name="link-mode" value="system" bind:group={mode} onchange={reset} class="mt-1" />
          <span>Adresse des Newsletter-Systems<span class="block text-xs text-muted-foreground">Wie bisher, ohne Einrichtung: <span class="laden-wert">{value.system_url}</span></span></span>
        </label>
        <label class="flex items-start gap-2 text-sm">
          <input type="radio" name="link-mode" value="subdomain" bind:group={mode} onchange={reset} class="mt-1" />
          <span>Eigene Domain (DNS)<span class="block text-xs text-muted-foreground">Zum Beispiel news.ihre-praxis.de. Die Seiten sehen aus wie hier, mit Ihrer Farbe und Ihrem Namen.</span></span>
        </label>
        <label class="flex items-start gap-2 text-sm">
          <input type="radio" name="link-mode" value="website" bind:group={mode} onchange={reset} class="mt-1" />
          <span>Über Ihre Website<span class="block text-xs text-muted-foreground">Zum Beispiel www.ihre-praxis.de/newsletter.php. Die Seite sieht aus wie Ihre Website; sie braucht PHP.</span></span>
        </label>
      </fieldset>
      {#if mode === 'subdomain'}
        <Feld id="link-host" titel="Eigene Domain" hinweis="Nur die Adresse, ohne https:// und ohne Pfad." fehler={errorFor('link_host')}>
          <Input id="link-host" bind:value={host} oninput={reset} aria-invalid={errorFor('link_host') ? 'true' : undefined} aria-describedby={errorFor('link_host') ? 'link-host-hinweis link-host-fehler' : 'link-host-hinweis'} placeholder="news.ihre-praxis.de" autocomplete="off" spellcheck={false} />
        </Feld>
        <ol class="m-0 grid list-decimal gap-2 pl-5 text-sm">
          <li>Beim Anbieter Ihrer Domain einen DNS-Eintrag anlegen, der <strong>{(!errorFor('link_host') && host.trim()) || 'news.ihre-praxis.de'}</strong> auf <strong>{value.system_host}</strong> zeigen lässt. Diese Art heißt dort „CNAME“.</li>
          <li>Wer den Server betreut, schaltet die Adresse dort frei und richtet die sichere Verbindung (https) ein. Fachwörter dafür: Reverse-Proxy und Zertifikat.</li>
          <li>Hier „Prüfen und speichern“ drücken. Erst nach bestandener Prüfung verwenden neue Mails die Adresse.</li>
        </ol>
      {/if}
      {#if mode === 'website'}
        <ol class="m-0 grid list-decimal gap-3 pl-5 text-sm">
          <li>
            Die Dateien herunterladen, entpacken und auf Ihre Website laden: die Datei newsletter.php und den Ordner newsletter-sdk (PHP-Bibliothek des Newsletter-Systems), beide in denselben Ordner.
            <span class="mt-2 flex"><a class="inline-flex min-h-9 items-center pointer-coarse:min-h-11 gap-2 rounded-lg border px-3 text-sm font-medium hover:bg-accent" href={href('/api/website-files')} download="newsletter-website.zip"><Download size={16} aria-hidden="true" />Dateien herunterladen (ZIP)</a></span>
          </li>
          <li>
            Die Schlüsseldatei außerhalb des Web-Ordners ablegen und ihren Pfad in newsletter.php eintragen.
            <span class="mt-2 flex flex-wrap items-center gap-2">
              {#if !value.website_key}
                <Button type="button" variant="outline" size="sm" disabled={running} onclick={newKey}>Schlüsseldatei erzeugen</Button>
              {:else if !confirmKey}
                <span class="text-xs text-muted-foreground">Ein Schlüssel ist eingerichtet.</span>
                <Button type="button" variant="outline" size="sm" disabled={running} onclick={() => (confirmKey = true)}>Neue Schlüsseldatei erzeugen</Button>
              {:else}
                <span class="text-xs">Der bisherige Schlüssel gilt dann sofort nicht mehr.</span>
                <Button type="button" variant="destructive" size="sm" disabled={running} onclick={newKey}>Neu erzeugen</Button>
                <Button type="button" variant="outline" size="sm" onclick={() => (confirmKey = false)}>Abbrechen</Button>
              {/if}
            </span>
          </li>
          <li>Die Adresse der Seite unten eintragen und „Prüfen und speichern“ drücken.</li>
        </ol>
        <Feld id="link-page" titel="Seite auf Ihrer Website" hinweis="Vollständig, mit https:// und newsletter.php." fehler={errorFor('link_page')}>
          <Input id="link-page" bind:value={pageUrl} oninput={reset} aria-invalid={errorFor('link_page') ? 'true' : undefined} aria-describedby={errorFor('link_page') ? 'link-page-hinweis link-page-fehler' : 'link-page-hinweis'} placeholder="https://www.ihre-praxis.de/newsletter.php" autocomplete="off" spellcheck={false} />
        </Feld>
      {/if}
      {#if message}<Meldung art={message.art === 'error' ? 'fehler' : 'ok'}>{message.text}</Meldung>{/if}
      <div><Button type="submit" variant={secondary ? 'outline' : 'default'} disabled={running}>{running ? 'Wird geprüft …' : mode === 'system' ? 'Übernehmen' : 'Prüfen und speichern'}</Button></div>
    </form>
    {#if value.earlier_hosts.length}
      <div class="grid gap-2 text-sm">
        <h3 class="m-0 text-sm font-medium">Frühere Adressen</h3>
        <p class="m-0 text-xs text-muted-foreground">Links in älteren Mails funktionieren über sie weiter. Erst nach dem Entfernen nicht mehr.</p>
        <ul class="m-0 grid list-none gap-2 p-0">
          {#each value.earlier_hosts as h (h)}
            <li class="flex flex-wrap items-center gap-2"><span class="[overflow-wrap:anywhere]">{h}</span><Button type="button" variant="outline" size="sm" disabled={running} onclick={() => remove(h)}>Entfernen</Button></li>
          {/each}
        </ul>
      </div>
    {/if}
  {/if}
</section>
