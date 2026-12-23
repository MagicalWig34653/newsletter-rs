<script lang="ts" module>
  /** The mailbox returned mail is collected from; only whoever manages all mail servers gets it. */
  export type Bounces = {
    host: string;
    port: number;
    tls: 'required' | 'wrapper' | 'none';
    username: string;
    password_saved: boolean;
    checked_at: string | null;
    error: string | null;
  };
</script>

<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage } from './api.svelte';
  import Feld from './Feld.svelte';
  import Meldung from './Meldung.svelte';

  type Server = { id: number; bezeichnung: string; benutzer?: string; bounces?: Bounces | null };

  let { server = $bindable(), saved }: { server: Server | null; saved: (id: number, text: string) => void } = $props();

  let host = $state('');
  let port = $state('993');
  let tls = $state('wrapper');
  let username = $state('');
  let password = $state('');
  let error = $state<string | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (!server) return;
    const b = server.bounces;
    host = b?.host ?? '';
    port = String(b?.port ?? 993);
    tls = b?.tls ?? 'wrapper';
    username = b?.username ?? (server.benutzer?.includes('@') ? server.benutzer : '');
    password = '';
    error = null;
  });

  // The message stands above the sticky button row: scroll it clear of the buttons (small screens).
  function reveal(el: HTMLElement) {
    el.scrollIntoView({ block: 'center' });
  }

  async function send(off: boolean) {
    if (!server) return;
    if (!off && !host.trim()) {
      error = 'Bitte die Server-Adresse des Posteingangs eingeben.';
      return;
    }
    const id = server.id;
    const name = server.bezeichnung;
    busy = true;
    error = null;
    const r = await anfrage('POST', `mail-servers/${id}/bounces`, off ? { host: '' } : { host, port: Number(port) || 0, tls, username, password });
    busy = false;
    if (r.status !== 200) {
      error = r.fehler;
      return;
    }
    server = null;
    saved(id, off ? `Die Rückläufer für „${name}“ werden nicht mehr abgeholt.` : `Die Anmeldung am Postfach hat geklappt. Die Rückläufer für „${name}“ werden jetzt alle paar Minuten abgeholt.`);
  }
</script>

<Dialog.Root open={server !== null} onOpenChange={(o) => { if (!o) server = null; }}>
  <Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-lg">
    <form class="grid gap-4" onsubmit={(e) => { e.preventDefault(); send(false); }} novalidate>
      <Dialog.Header>
        <Dialog.Title>Rückläufer abholen</Dialog.Title>
        <Dialog.Description>Kommt eine Mail nicht an, schickt der Empfänger-Server eine Meldung an das Postfach zurück. Hier steht, wie dieses Postfach gelesen wird; danach stehen die Meldungen im Bericht des Versands. Es wird nur gelesen, nichts gelöscht oder verändert.</Dialog.Description>
      </Dialog.Header>
      <div class="grid gap-4 sm:grid-cols-[1fr_7rem]">
        <Feld id="bounce-host" titel="Server-Adresse (IMAP)">
          <Input id="bounce-host" autocomplete="off" placeholder="imap.beispiel.test" bind:value={host} />
        </Feld>
        <Feld id="bounce-port" titel="Port">
          <Input id="bounce-port" inputmode="numeric" autocomplete="off" bind:value={port} />
        </Feld>
      </div>
      <Feld id="bounce-tls" titel="Verschlüsselung">
        <select id="bounce-tls" class="h-9 rounded-md border bg-background px-3 text-sm" bind:value={tls}>
          <option value="wrapper">TLS von Anfang an (üblich, Port 993)</option>
          <option value="required">STARTTLS (Port 143)</option>
          <option value="none">Keine (nur für Testserver)</option>
        </select>
      </Feld>
      <Feld id="bounce-username" titel="Benutzername" hinweis="Das Postfach, in dem die Meldungen ankommen: bei einer fremden Absender-Domain das, über das verschickt wird, sonst meist das der Absenderadresse.">
        <Input id="bounce-username" autocomplete="off" bind:value={username} aria-describedby="bounce-username-hinweis" />
      </Feld>
      <Feld id="bounce-password" titel="Passwort" hinweis={server?.bounces?.password_saved ? 'Ist gespeichert und wird nie angezeigt. Leer lassen, um es zu behalten.' : 'Wird verschlüsselt gespeichert und nie wieder angezeigt.'}>
        <Input id="bounce-password" type="password" autocomplete="new-password" bind:value={password} aria-describedby="bounce-password-hinweis" />
      </Feld>
      {#if error}<div use:reveal><Meldung>{error}</Meldung></div>{/if}
      <Dialog.Footer class="sticky -bottom-4 bg-popover">
        {#if server?.bounces}<Button type="button" variant="ghost" class="sm:mr-auto" disabled={busy} onclick={() => send(true)}>Nicht mehr abholen</Button>{/if}
        <Button type="button" variant="outline" onclick={() => (server = null)}>Abbrechen</Button>
        <Button type="submit" disabled={busy}>{busy ? 'Wird geprüft …' : 'Prüfen und speichern'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
