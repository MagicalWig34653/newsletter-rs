<script lang="ts">
  // Card "Adresse in E-Mails" (card 9BE7E000): which address the links in mails to readers use.
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { anfrage } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  export type LinkAddress = {
    mode: 'system' | 'subdomain' | 'website';
    host: string | null;
    url: string;
    system_url: string;
    system_host: string;
    earlier_hosts: string[];
  };

  let { value, editable, saved }: { value: LinkAddress; editable: boolean; saved: () => Promise<void> } = $props();

  // svelte-ignore state_referenced_locally
  let mode = $state<'system' | 'subdomain'>(value.mode === 'subdomain' ? 'subdomain' : 'system');
  // svelte-ignore state_referenced_locally
  let host = $state(value.host ?? '');
  let running = $state(false);
  let message = $state<{ art: 'ok' | 'fehler'; text: string } | null>(null);

  async function save(e: SubmitEvent) {
    e.preventDefault();
    running = true;
    message = null;
    const r = await anfrage('POST', 'link-address', { mode, host: host.trim() });
    running = false;
    if (r.status === 200) {
      message = {
        art: 'ok',
        text: mode === 'system' ? 'Gespeichert. Neue Mails verwenden die Adresse des Newsletter-Systems.' : 'Geprüft und gespeichert. Neue Mails verwenden diese Adresse.',
      };
      await saved();
    } else message = { art: 'fehler', text: r.fehler ?? '' };
  }

  async function remove(h: string) {
    running = true;
    message = null;
    const r = await anfrage('POST', 'link-address/remove', { host: h });
    running = false;
    if (r.status === 200) {
      message = { art: 'ok', text: `${h} ist entfernt.` };
      await saved();
    } else message = { art: 'fehler', text: r.fehler ?? '' };
  }
</script>

<section class="grid gap-4 rounded-xl border p-5 lg:col-span-2" aria-labelledby="link-address">
  <div>
    <h2 id="link-address" class="text-base">Adresse in E-Mails</h2>
    <p class="m-0 text-sm text-muted-foreground">Über diese Adresse laufen die Links zum Bestätigen und Abmelden in allen Mails an Ihre Leser. Ein Formular kann für seinen Bestätigungslink eine eigene Adresse haben (unter „Formulare“).</p>
  </div>
  <dl class="m-0 grid gap-1 text-sm sm:grid-cols-[12rem_1fr]">
    <dt class="text-muted-foreground">Gilt gerade</dt>
    <dd class="m-0 [overflow-wrap:anywhere]">{value.url}</dd>
  </dl>
  {#if editable}
    <form class="grid gap-4" onsubmit={save} novalidate>
      <fieldset class="m-0 grid gap-2 border-0 p-0">
        <legend class="mb-1 text-sm font-medium">Weg</legend>
        <label class="flex items-start gap-2 text-sm">
          <input type="radio" name="link-mode" value="system" bind:group={mode} class="mt-1" />
          <span>Adresse des Newsletter-Systems<span class="block text-xs text-muted-foreground">Wie bisher, ohne Einrichtung: {value.system_url}</span></span>
        </label>
        <label class="flex items-start gap-2 text-sm">
          <input type="radio" name="link-mode" value="subdomain" bind:group={mode} class="mt-1" />
          <span>Eigene Unteradresse (DNS)<span class="block text-xs text-muted-foreground">Zum Beispiel news.ihre-praxis.de. Die Seiten sehen aus wie hier, mit Ihrer Farbe und Ihrem Namen.</span></span>
        </label>
      </fieldset>
      {#if mode === 'subdomain'}
        <Feld id="link-host" titel="Unteradresse" hinweis="Nur die Adresse, ohne https:// und ohne Pfad.">
          <Input id="link-host" bind:value={host} oninput={() => (message = null)} placeholder="news.ihre-praxis.de" autocomplete="off" spellcheck={false} />
        </Feld>
        <ol class="m-0 grid list-decimal gap-2 pl-5 text-sm">
          <li>Beim Anbieter Ihrer Domain einen DNS-Eintrag anlegen: <strong>{host.trim() || 'news.ihre-praxis.de'}</strong> als CNAME auf <strong>{value.system_host}</strong>.</li>
          <li>Der Betreiber des Servers trägt die Adresse im Reverse-Proxy ein (mit Zertifikat).</li>
          <li>Hier „Prüfen und speichern“ drücken. Erst nach bestandener Prüfung verwenden neue Mails die Adresse.</li>
        </ol>
      {/if}
      {#if message}<Meldung art={message.art}>{message.text}</Meldung>{/if}
      <div><Button type="submit" disabled={running}>{running ? 'Wird geprüft …' : mode === 'subdomain' ? 'Prüfen und speichern' : 'Übernehmen'}</Button></div>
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
