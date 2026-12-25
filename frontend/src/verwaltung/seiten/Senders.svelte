<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { AtSign, Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, geheZu, href } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Kopf from '../Kopf.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import SenderStatus from '../SenderStatus.svelte';
  import { domainOf, type Sender, type ServerChoice } from '../senders';

  /**
   * Senders (card CE415332): name and address a newsletter is sent with, the mail server it goes out over and how
   * it is signed (DKIM). The DNS entries of each sender's domain are on its own page.
   */
  type Form = { name: string; address: string; reply_to: string; mail_server: string; dkim_mode: 'own' | 'provider'; dkim_selector: string; standard: boolean };

  let list = $state<Sender[] | null>(null);
  let servers = $state<ServerChoice[]>([]);
  let operator = $state(false);
  let assignment = $state<number | null>(null);
  let loadError = $state<string | null>(null);
  let message = $state<{ art: 'ok' | 'warnung' | 'fehler'; text: string; at?: number } | null>(null);
  let busy = $state(false);

  let open = $state(false);
  let editing = $state<Sender | null>(null);
  let f = $state<Form>(empty());
  let formError = $state<string | null>(null);
  /** The form field a message belongs to (from the server's „feld“): marked, described and focused. */
  let errorField = $state<string | null>(null);
  const FIELD_ID: Record<string, string> = { name: 'sender-name', address: 'sender-address', reply_to: 'sender-reply', mail_server: 'sender-server', dkim_selector: 'sender-selector' };
  const fieldError = (field: string) => (errorField === field ? formError : null);
  let deleteAsk = $state<Sender | null>(null);

  function empty(): Form {
    return { name: '', address: '', reply_to: '', mail_server: '', dkim_mode: 'own', dkim_selector: '', standard: false };
  }

  const defaultSender = $derived((list ?? []).find((s) => s.standard) ?? null);
  const domain = $derived(domainOf(f.address));

  async function load() {
    loadError = null;
    const r = await anfrage<{ senders: Sender[]; mail_servers: ServerChoice[]; assignment: number | null; operator: boolean }>('GET', 'senders');
    if (r.status !== 200) {
      loadError = r.fehler;
      return;
    }
    operator = r.daten.operator;
    assignment = r.daten.assignment;
    servers = r.daten.mail_servers;
    list = r.daten.senders;
  }
  /** The load in progress: a new sender opens only once its preselected mail server is known. */
  let loading: Promise<void>;
  onMount(() => void (loading = load()));

  async function create() {
    await loading;
    if (!list || !servers.length) return;
    editing = null;
    f = empty();
    f.mail_server = String(servers.find((s) => s.standard)?.id ?? servers[0]?.id ?? '');
    f.standard = !(list ?? []).length;
    formError = null;
    errorField = null;
    open = true;
  }

  function edit(s: Sender) {
    editing = s;
    f = { name: s.name, address: s.address, reply_to: s.reply_to, mail_server: String(s.mail_server.id), dkim_mode: s.dkim_mode, dkim_selector: s.dkim_selector ?? '', standard: s.standard };
    formError = null;
    errorField = null;
    open = true;
  }

  function reveal(el: HTMLElement) {
    el.scrollIntoView({ block: 'center' });
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    formError = null;
    errorField = null;
    const payload = { ...f, mail_server: Number(f.mail_server), standard: !editing && f.standard };
    const r = editing ? await anfrage('POST', `senders/${editing.id}`, payload) : await anfrage<{ id: number }>('POST', 'senders', payload);
    busy = false;
    if (r.status !== 200) {
      formError = r.fehler;
      const field = (r.daten as { feld?: unknown } | null)?.feld;
      if (typeof field === 'string' && FIELD_ID[field]) {
        errorField = field;
        await tick();
        document.getElementById(FIELD_ID[field])?.focus();
      }
      return;
    }
    open = false;
    const id = editing?.id ?? (r.daten as { id?: number } | null)?.id;
    await load();
    if (!editing && id) {
      // New sender: straight to its DNS entries, that is the next thing to do.
      geheZu(`/senders/${id}`);
      return;
    }
    message = { art: 'ok', text: `„${f.name.trim()}“ ist gespeichert.` };
  }

  async function makeDefault(s: Sender) {
    busy = true;
    message = null;
    const r = await anfrage('POST', `senders/${s.id}/default`);
    await load();
    busy = false;
    message = r.status === 200
      ? { art: 'ok', at: s.id, text: `„${s.name}“ ist jetzt der Standard. Alle Newsletter ohne eigene Auswahl versenden damit.` }
      : { art: 'fehler', at: s.id, text: r.fehler ?? '' };
  }

  async function assign(e: Event) {
    const chosen = (e.currentTarget as HTMLSelectElement).value;
    busy = true;
    message = null;
    const r = await anfrage('POST', 'senders/assignment', { sender: chosen === 'standard' ? null : Number(chosen) });
    await load();
    busy = false;
    if (r.abgebrochen) return;
    const now = (list ?? []).find((s) => s.used_here);
    message = r.status === 200
      ? { art: 'ok', text: `Dieser Newsletter versendet jetzt als „${now?.name ?? ''}“ <${now?.address ?? ''}>. Offene Entwürfe brauchen vor der Freigabe eine neue Test-Mail.` }
      : { art: 'fehler', text: r.fehler ?? '' };
  }

  async function remove(s: Sender) {
    busy = true;
    const r = await anfrage('POST', `senders/${s.id}/delete`);
    busy = false;
    deleteAsk = null;
    await load();
    message = r.status === 200 ? { art: 'ok', text: `„${s.name}“ ist gelöscht.` } : { art: 'fehler', text: r.fehler ?? '' };
  }

  const names = (n: string[]) => n.map((x) => `„${x}“`).join(', ');

  function deleteBlock(s: Sender): string | null {
    if (s.standard) return 'Er ist der Standard. Machen Sie zuerst einen anderen zum Standard.';
    if (s.assigned_to?.length) return `Er ist ausgewählt bei: ${names(s.assigned_to)}. Wählen Sie dort zuerst einen anderen.`;
    if (s.in_use > 0) return 'Ein Versand mit diesem Absender ist noch nicht fertig.';
    return null;
  }

  const DKIM_WORD = { own: 'Das Newslettersystem unterschreibt selbst', provider: 'Schlüssel vom Mail-Anbieter' } as const;
</script>

<Kopf titel="Absender">
  {#snippet details()}Mit welchem Namen und welcher Adresse Newsletter ankommen, über welchen <a class="text-brand underline underline-offset-2" href={href('/mail-servers')}>Mailserver</a> sie hinausgehen und was dafür bei der Domain eingetragen sein muss.{/snippet}
  {#snippet aktionen()}
    <!-- Keeps its room while the list loads and when the button stands below, so nothing moves. -->
    {#if app.darf('superadmin')}<Button class={list && !list.length ? 'invisible transition-none' : ''} onclick={create} disabled={!!list && !servers.length}><Plus size={16} aria-hidden="true" />Absender anlegen</Button>{/if}
  {/snippet}
</Kopf>

{#if message && message.at === undefined}<div class="mb-4"><Meldung art={message.art}>{message.text}</Meldung></div>{/if}

<div class="page-scroll">
  {#if loadError}
    <Ladefehler text={loadError} erneut={load} />
  {:else if !list}
    <Laden />
  {:else if list.length === 0}
    <section class="grid justify-items-center gap-3 rounded-xl border border-dashed p-8 text-center">
      <AtSign size={32} class="text-muted-foreground" aria-hidden="true" />
      <h2 class="m-0 text-base">Noch kein Absender eingerichtet</h2>
      {#if !servers.length}
        <p class="m-0 max-w-md text-sm text-muted-foreground">Ein Absender braucht einen Mailserver, über den die Mails hinausgehen. Legen Sie zuerst unter <a href={href('/mail-servers')}>„Mailserver“</a> einen an.</p>
      {:else if operator}
        <p class="m-0 max-w-md text-sm text-muted-foreground">Ohne Absender gehen keine Mails hinaus. Sie brauchen den Namen, der im Postfach erscheinen soll, die Adresse, z. B. „Praxis Muster“ und newsletter@praxis.example.test, und einen der <a class="text-brand underline underline-offset-2" href={href('/mail-servers')}>Mailserver</a>.</p>
        <Button onclick={create}><Plus size={16} aria-hidden="true" />Ersten Absender anlegen</Button>
      {:else}
        <p class="m-0 max-w-md text-sm text-muted-foreground">Einen Absender legt an, wer alle Newsletter verwaltet.</p>
      {/if}
    </section>
  {:else}
    {#if list.length > 1}
      <section class="mb-3 grid min-w-0 gap-2 rounded-xl border bg-card p-4">
        <label for="sender-assignment" class="text-sm font-semibold">Dieser Newsletter versendet als</label>
        <select id="sender-assignment" class="h-9 w-full max-w-md min-w-0 rounded-md border bg-background px-3 text-sm" value={assignment === null ? 'standard' : String(assignment)} disabled={busy} onchange={assign} aria-describedby="sender-assignment-hint">
          <option value="standard">Standard{defaultSender ? ` („${defaultSender.name}“ <${defaultSender.address}>)` : ''}</option>
          {#each list.filter((s) => !s.standard) as s (s.id)}<option value={String(s.id)}>{s.name} &lt;{s.address}&gt;</option>{/each}
        </select>
        <p id="sender-assignment-hint" class="m-0 text-xs text-muted-foreground">Gilt für Newsletter, Bestätigungs-Mails und Willkommens-Mails dieses Newsletters. Wechselt der Standard, folgt ein Newsletter mit „Standard“ automatisch.</p>
      </section>
    {/if}
    <ul class="m-0 grid list-none gap-3 p-0 2xl:grid-cols-2">
      {#each list as s (s.id)}
        {@const block = deleteBlock(s)}
        <li class="flex min-w-0 flex-col gap-3 rounded-xl border p-4" data-testid="sender-{s.id}">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <strong class="truncate">{s.name}</strong>
              {#if s.standard}<span class="rounded-sm bg-brand-soft px-2 text-xs font-medium text-brand">Standard</span>{/if}
              {#if s.used_here && list.length > 1}<span class="rounded-sm border px-2 text-xs font-medium text-muted-foreground">Versendet diesen Newsletter</span>{/if}
            </div>
            <div class="truncate text-sm text-muted-foreground">{s.address}</div>
          </div>
          <SenderStatus status={s.status} domain={s.domain} />
          <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
            <dt class="text-muted-foreground">Domain</dt><dd class="m-0 min-w-0 break-words">{s.domain}</dd>
            <dt class="text-muted-foreground">Mailserver</dt><dd class="m-0 min-w-0 break-words">{s.mail_server.bezeichnung}</dd>
            <dt class="text-muted-foreground">Unterschrift</dt><dd class="m-0">{DKIM_WORD[s.dkim_mode]}</dd>
            {#if s.reply_to}<dt class="text-muted-foreground">Antworten an</dt><dd class="m-0 min-w-0 break-words">{s.reply_to}</dd>{/if}
            {#if operator}
              <dt class="text-muted-foreground">Genutzt von</dt><dd class="m-0 min-w-0 break-words">{s.standard ? 'allen Newslettern ohne eigene Auswahl' : s.assigned_to?.length ? `Newsletter ${names(s.assigned_to)}` : 'noch keinem Newsletter'}</dd>
            {/if}
          </dl>
          <div class="mt-auto flex flex-wrap gap-2">
            <Button variant="outline" size="sm" href={href(`/senders/${s.id}`)} aria-label="DNS-Einträge von {s.domain} ({s.name})">DNS-Einträge</Button>
            {#if operator}
              <Button variant="outline" size="sm" onclick={() => edit(s)} aria-label="{s.name} bearbeiten">Bearbeiten</Button>
              {#if !s.standard}<Button variant="outline" size="sm" disabled={busy} onclick={() => makeDefault(s)} aria-label="{s.name} zum Standard machen">Zum Standard machen</Button>{/if}
              {#if block}
                <Button variant="outline" size="sm" disabled aria-label="{s.name} löschen" aria-describedby="sender-block-{s.id}">Löschen</Button>
              {:else}
                <Button variant="destructive" size="sm" onclick={() => (deleteAsk = s)} aria-label="{s.name} löschen">Löschen</Button>
              {/if}
            {/if}
          </div>
          {#if message && message.at === s.id}<Meldung art={message.art}>{message.text}</Meldung>{/if}
          {#if block && operator}<p id="sender-block-{s.id}" class="m-0 text-xs text-muted-foreground">Löschen nicht möglich: {block}</p>{/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-lg">
    <form class="grid gap-4" onsubmit={save} novalidate>
      <Dialog.Header>
        <Dialog.Title>{editing ? `„${editing.name}“ bearbeiten` : 'Absender anlegen'}</Dialog.Title>
        <Dialog.Description>Danach zeigt die Seite des Absenders, was bei der Domain einzutragen ist.</Dialog.Description>
      </Dialog.Header>
      <Feld id="sender-name" fehler={fieldError('name')} titel="Name" hinweis="So erscheint der Absender im Postfach. Nur der Name, z. B. „Praxis Muster“.">
        <Input id="sender-name" autocomplete="off" bind:value={f.name} aria-describedby="sender-name-hinweis{fieldError('name') ? ' sender-name-fehler' : ''}" aria-invalid={fieldError('name') ? 'true' : undefined} />
      </Feld>
      <Feld id="sender-address" fehler={fieldError('address')} titel="E-Mail-Adresse" hinweis={domain ? `Domain: ${domain}` : 'Die Domain ist der Teil nach dem @.'}>
        <Input id="sender-address" type="email" autocomplete="off" bind:value={f.address} aria-describedby="sender-address-hinweis{fieldError('address') ? ' sender-address-fehler' : ''}" aria-invalid={fieldError('address') ? 'true' : undefined} />
      </Feld>
      <Feld id="sender-reply" fehler={fieldError('reply_to')} titel="Antworten gehen an (freiwillig)" hinweis="Leer lassen, wenn Antworten an die Absenderadresse gehen sollen.">
        <Input id="sender-reply" type="email" autocomplete="off" bind:value={f.reply_to} aria-describedby="sender-reply-hinweis{fieldError('reply_to') ? ' sender-reply-fehler' : ''}" aria-invalid={fieldError('reply_to') ? 'true' : undefined} />
      </Feld>
      <Feld id="sender-server" fehler={fieldError('mail_server')} titel="Mailserver" hinweis="Über diesen Postausgang gehen die Mails hinaus.">
        <select id="sender-server" class="h-9 rounded-md border bg-background px-3 text-sm" bind:value={f.mail_server} aria-describedby="sender-server-hinweis{fieldError('mail_server') ? ' sender-server-fehler' : ''}" aria-invalid={fieldError('mail_server') ? 'true' : undefined}>
          {#each servers as m (m.id)}<option value={String(m.id)}>{m.bezeichnung}</option>{/each}
        </select>
      </Feld>
      <fieldset class="m-0 grid gap-2 border-0 p-0">
        <legend class="mb-1 text-sm font-semibold">Digitale Unterschrift (DKIM)</legend>
        <label class="flex items-start gap-2.5 rounded-lg border p-3 text-sm has-[:checked]:border-brand">
          <input type="radio" name="dkim" value="own" class="mt-0.5 size-4 accent-[var(--color-brand)]" bind:group={f.dkim_mode} />
          <span><strong class="font-medium">Das Newslettersystem unterschreibt selbst</strong><br /><span class="text-muted-foreground">Empfohlen. Es erzeugt einen Schlüssel für diese Domain; Sie tragen danach einen Eintrag bei der Domain ein.</span></span>
        </label>
        <label class="flex items-start gap-2.5 rounded-lg border p-3 text-sm has-[:checked]:border-brand">
          <input type="radio" name="dkim" value="provider" class="mt-0.5 size-4 accent-[var(--color-brand)]" bind:group={f.dkim_mode} />
          <span><strong class="font-medium">Schlüssel vom Mail-Anbieter</strong><br /><span class="text-muted-foreground">Der Mail-Anbieter unterschreibt. Hier wird nur geprüft, ob sein Schlüssel bei der Domain steht.</span></span>
        </label>
        {#if f.dkim_mode === 'provider'}
          <Feld id="sender-selector" fehler={fieldError('dkim_selector')} titel="Selector laut Mail-Anbieter (freiwillig)" hinweis="Der erste Teil des DKIM-Namens, z. B. „selector1“ bei selector1._domainkey. Leer lassen: Dann werden die üblichen Namen geprüft.">
            <Input id="sender-selector" autocomplete="off" autocapitalize="off" spellcheck={false} bind:value={f.dkim_selector} aria-describedby="sender-selector-hinweis{fieldError('dkim_selector') ? ' sender-selector-fehler' : ''}" aria-invalid={fieldError('dkim_selector') ? 'true' : undefined} />
          </Feld>
        {/if}
        {#if editing && editing.dkim_mode === 'own' && f.dkim_mode === 'provider'}
          <Meldung art="warnung">Der Schlüssel des Newslettersystems wird beim Speichern gelöscht. Wechseln Sie erst, wenn der Eintrag des Mail-Anbieters bei der Domain steht.</Meldung>
        {/if}
      </fieldset>
      {#if !editing && (list ?? []).length}
        <label class="flex items-center gap-2.5 text-sm">
          <input type="checkbox" class="size-4 accent-[var(--color-brand)]" bind:checked={f.standard} />
          Standard: alle Newsletter ohne eigene Auswahl versenden damit
        </label>
      {/if}
      {#if formError && !errorField}<div use:reveal><Meldung>{formError}</Meldung></div>{/if}
      <Dialog.Footer class="sticky -bottom-4 bg-popover shadow-[0_-8px_12px_-8px_rgb(0_0_0/0.15)]">
        <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
        <Button type="submit" disabled={busy}>{editing ? 'Speichern' : 'Anlegen'}</Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root open={deleteAsk !== null} onOpenChange={(o) => { if (!o) deleteAsk = null; }}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>„{deleteAsk?.name}“ löschen?</Dialog.Title>
      <Dialog.Description>
        {#if deleteAsk?.dkim_mode === 'own'}
          Name, Adresse und der Schlüssel, mit dem das Newslettersystem unterschreibt, werden entfernt. Fertige Newsletter
          behalten ihren Bericht. Den DKIM-Eintrag {deleteAsk.dkim_selector}._domainkey.{deleteAsk.domain} bei der Domain
          können Sie danach löschen.
        {:else}
          Name und Adresse werden entfernt. Fertige Newsletter behalten ihren Bericht. Den DKIM-Eintrag bei der Domain
          bitte nicht löschen: Er gehört Ihrem Mail-Anbieter, der damit alle Mails von {deleteAsk?.domain} unterschreibt.
        {/if}
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (deleteAsk = null)}>Abbrechen</Button>
      <Button variant="destructive" disabled={busy} onclick={() => deleteAsk && remove(deleteAsk)}>Löschen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
