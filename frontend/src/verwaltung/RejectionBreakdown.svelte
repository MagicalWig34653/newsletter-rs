<script lang="ts">
  // One reason of "Warum abgewiesen" broken down by website, form and step (card 3D2D4F65). A website that was turned
  // away as foreign can be allowed here; it goes through the same save as the list under "Formulare und Seiten".
  import { tick } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { adminRequest as request } from './api.svelte';
  import ConfirmDialog from './ConfirmDialog.svelte';
  import LoadError from './Ladefehler.svelte';
  import Alert from './Meldung.svelte';

  type Row = { form: string; step: 'check' | 'submit'; count: number };
  type Site = { hostname: string; count: number; last_day: string; allowed: boolean; allowable: boolean; rows: Row[] };
  type Breakdown = { total: number; sites: Site[] };

  let {
    reason,
    title,
    total,
    way,
    today,
    editable,
    allow,
    onclose,
  }: {
    reason: string;
    title: string;
    /** The number the overview shows for the reason; it also holds rejections counted before the breakdown existed. */
    total: number;
    /** The entry chosen in the overview, or 'all'. */
    way: string;
    today: string;
    editable: boolean;
    /** Adds the website to the allowed ones; returns the refusal in words, or null. */
    allow: (hostname: string) => Promise<string | null>;
    onclose: () => void;
  } = $props();

  let data = $state<Breakdown | null>(null);
  let failed = $state(false);
  let asked = $state<string | null>(null);
  let confirm = $state(false);
  // The answer to "allow" belongs to the website it was asked for, so it shows where the person tapped.
  let message = $state<{ art: 'ok' | 'fehler'; hostname: string; text: string } | null>(null);
  let messageBox = $state<HTMLElement | null>(null);
  let busy = $state(false);

  const STEPS = { check: 'Prüfung gestartet', submit: 'Anmeldung abgeschickt' };
  const count = (n: number) => n.toLocaleString('de-DE');
  const name = (hostname: string) => (hostname === '' ? 'ohne Adresse' : hostname === '*' ? 'weitere' : hostname);
  const HINTS: Record<string, string> = {
    '': 'Kein normaler Aufruf aus einem Browser, oder eine Datei vom eigenen Rechner.',
    '*': 'Adressen, die an einem Tag über der Grenze von 20 lagen.',
  };

  function last(day: string) {
    const ago = Math.round((Date.parse(today) - Date.parse(day)) / 86_400_000);
    if (ago <= 0) return 'zuletzt heute';
    if (ago === 1) return 'zuletzt gestern';
    return `zuletzt am ${new Date(`${day}T12:00:00Z`).toLocaleDateString('de-DE', { day: 'numeric', month: 'numeric' })}`;
  }

  async function load() {
    failed = false;
    const query = new URLSearchParams({ reason, ...(way === 'all' ? {} : { way }) });
    const r = await request<Breakdown>('GET', `signup-protection/rejections?${query}`);
    if (r.cancelled) return;
    if (r.status === 200) data = r.data;
    else failed = true;
  }
  void load();

  async function confirmed() {
    const hostname = asked;
    if (hostname === null) return;
    busy = true;
    message = null;
    const refusal = await allow(hostname);
    if (refusal === null) {
      await load();
      message = { art: 'ok', hostname, text: `${hostname} ist jetzt erlaubt. Formulare von dort werden ab sofort angenommen.` };
    } else message = { art: 'fehler', hostname, text: refusal };
    busy = false;
    await tick();
    messageBox?.focus({ preventScroll: true });
    messageBox?.scrollIntoView({ block: 'nearest' });
  }
</script>

<Dialog.Root open onOpenChange={(open) => { if (!open) onclose(); }}>
  <Dialog.Content class="flex max-h-[calc(100dvh-2rem)] flex-col sm:max-w-lg" data-testid="breakdown">
    <Dialog.Header class="pr-8">
      <Dialog.Title>{title}</Dialog.Title>
      <Dialog.Description>{data && data.sites.length === 0 ? 'Letzte 30 Tage' : `${count(total)} in den letzten 30 Tagen, nach Website, Formular und Schritt.`}</Dialog.Description>
    </Dialog.Header>
    <!-- Without buttons inside, the list itself takes the focus, so the keyboard can scroll it. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class="-mx-4 grid min-h-0 gap-4 overflow-y-auto px-4 focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none" data-testid="breakdown-body" tabindex={editable && reason === 'bad_origin' ? undefined : 0}>
    {#if failed}
      <LoadError message="Die Aufschlüsselung konnte nicht geladen werden. Ihre Zahlen sind nicht verloren." endgueltig={false} retry={load} />
    {:else if !data}
      <div class="grid gap-3" aria-busy="true" aria-label="Wird geladen">
        {#each [1, 2, 3] as i (i)}<Skeleton class="h-20 w-full" />{/each}
      </div>
    {:else if data.sites.length === 0}
      <p class="m-0 text-muted-foreground">Noch nichts aufgeschlüsselt. Website und Formular werden erst seit dem Update gezählt; ältere Abweisungen gibt es nur als Summe.</p>
    {:else}
      <ul class="m-0 grid list-none gap-3 p-0">
        {#each data.sites as site (site.hostname)}
          <li class="grid gap-2 rounded-lg border p-3" data-testid="site">
            <div class="flex items-baseline justify-between gap-3">
              <strong class="min-w-0 wrap-anywhere">{name(site.hostname)}</strong>
              <strong>{count(site.count)}</strong>
            </div>
            <p class="m-0 -mt-1.5 text-xs text-muted-foreground">{last(site.last_day)}{site.allowed && reason === 'bad_origin' ? ' · inzwischen erlaubt' : ''}</p>
            {#if HINTS[site.hostname]}<p class="m-0 text-xs text-muted-foreground">{HINTS[site.hostname]}</p>{/if}
            <ul class="m-0 grid list-none gap-1.5 p-0">
              {#each site.rows as row (row.form + row.step)}
                <li class="flex justify-between gap-3 border-t pt-1.5">
                  <span class="min-w-0 break-words">{row.form}<span class="block text-xs text-muted-foreground">{STEPS[row.step]}</span></span>
                  <span>{count(row.count)}</span>
                </li>
              {/each}
            </ul>
            {#if message?.hostname === site.hostname}
              <div bind:this={messageBox} tabindex="-1" class="rounded-lg focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none"><Alert art={message.art}>{message.text}</Alert></div>
            {/if}
            {#if site.allowable && editable}
              <div><Button variant="outline" class="min-h-11" disabled={busy} onclick={() => { asked = site.hostname; confirm = true; }}>Diese Website erlauben</Button></div>
            {/if}
          </li>
        {/each}
      </ul>
      {#if data.total < total}
        <p class="m-0 text-xs text-muted-foreground">Aufgeschlüsselt sind {count(data.total)} davon. Ältere gibt es nur als Summe.</p>
      {/if}
      {#if !editable && reason === 'bad_origin'}
        <p class="m-0 text-xs text-muted-foreground">Websites erlauben darf, wer die Einstellungen des Newsletters verwalten darf.</p>
      {/if}
      <p class="m-0 text-xs text-muted-foreground">Die Adresse meldet der Browser und sie lässt sich fälschen: ein Hinweis, kein Beweis. Automatische Wiederholungen zählen nur einmal.</p>
    {/if}
    </div>
  </Dialog.Content>
</Dialog.Root>

<ConfirmDialog
  bind:open={confirm}
  title="Diese Website erlauben?"
  text={`Formulare auf ${asked} werden ab sofort angenommen. Erlauben Sie nur Adressen, die Ihnen gehören. Entfernen können Sie sie jederzeit unter „Formulare und Seiten“.`}
  highlight={asked ?? ''}
  action="Website erlauben"
  variant="default"
  onconfirm={confirmed}
/>
