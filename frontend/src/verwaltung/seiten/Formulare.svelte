<script lang="ts">
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, href } from '../api.svelte';
  import Kopf from '../Kopf.svelte';
  import Feld from '../Feld.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';

  // Opt-in ways (card B21060E7): one embeddable form per purpose; a confirmed entry sets the way's tag.
  type Way = { id: number; public_id: string; name: string; tag_id: number; tag_name: string; turnstile: boolean; turnstile_site_key: string | null; confirmation_mail: boolean; snippet: string };
  type Tag = { id: number; name: string };

  let ways = $state<Way[] | null>(null);
  let tags = $state<Tag[]>([]);
  let fehler = $state<string | null>(null);
  const darf = $derived(app.darf('newsletter.verwalten'));

  async function laden() {
    fehler = null;
    const [w, t] = await Promise.all([anfrage<Way[]>('GET', 'ways'), anfrage<Tag[]>('GET', 'tags')]);
    if (w.status === 200 && t.status === 200) {
      ways = w.daten;
      tags = t.daten;
    } else fehler = w.status === 200 ? t.fehler : w.fehler;
  }
  onMount(laden);

  // One dialog for new, edit, delete confirmation and the embed code.
  let offen = $state(false);
  let schritt = $state<'neu' | 'bearbeiten' | 'loeschen' | 'code'>('neu');
  let gewaehlt = $state<Way | null>(null);
  let name = $state('');
  let tagId = $state(0);
  let turnstile = $state(false);
  let siteKey = $state('');
  let feldFehler = $state<Record<string, string>>({});
  let dialogFehler = $state<string | null>(null);
  let laeuft = $state(false);
  let kopiert = $state(false);

  function oeffnen(w: Way | null, als: 'neu' | 'bearbeiten' | 'code' = w ? 'bearbeiten' : 'neu') {
    gewaehlt = w;
    schritt = als;
    name = w?.name ?? '';
    tagId = w?.tag_id ?? tags[0]?.id ?? 0;
    turnstile = w?.turnstile ?? false;
    siteKey = w?.turnstile_site_key ?? '';
    feldFehler = {};
    dialogFehler = null;
    kopiert = false;
    offen = true;
  }

  async function senden(pfad: string, inhalt?: unknown) {
    laeuft = true;
    feldFehler = {};
    dialogFehler = null;
    const r = await anfrage<{ feld?: string; id?: number }>('POST', pfad, inhalt);
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      const neu = schritt === 'neu';
      await laden();
      // After creating, show the code straight away: that is the next step.
      const w = neu ? ways?.find((x) => x.id === r.daten.id) : null;
      if (w) oeffnen(w, 'code');
      else offen = false;
    } else if (r.daten.feld) feldFehler = { [r.daten.feld]: r.fehler ?? '' };
    else dialogFehler = r.fehler;
  }

  function speichern(e: SubmitEvent) {
    e.preventDefault();
    const inhalt = { name: name.trim(), tag_id: tagId, turnstile, turnstile_site_key: siteKey.trim() || null };
    void senden(schritt === 'neu' ? 'ways' : `ways/${gewaehlt!.id}`, inhalt);
  }

  async function kopieren() {
    try {
      await navigator.clipboard.writeText(gewaehlt!.snippet);
      kopiert = true;
    } catch {
      // Without clipboard access: select it so the person can copy it.
      (document.getElementById('formular-code') as HTMLTextAreaElement | null)?.select();
    }
  }

  const tagMail = $derived(tags.length > 0);
</script>

<Kopf titel="Formulare" text="Anmeldeformulare für Ihre Website. Wer sich einträgt und bestätigt, bekommt den gewählten Tag.">
  {#snippet aktionen()}
    {#if darf && ways?.length}
      <Button onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neues Formular</Button>
    {/if}
  {/snippet}
</Kopf>

{#if ways && !darf}<p class="text-sm text-muted-foreground">Sie dürfen Formulare ansehen, aber nicht ändern.</p>{/if}

{#if fehler}
  <Ladefehler text="Die Formulare konnten nicht geladen werden." erneut={laden} />
{:else if !ways}
  <Laden form="liste" zeilen={2} />
{:else if ways.length === 0}
  <div class="inhalt-ein rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
    <p class="m-0 font-medium text-foreground">Noch keine Formulare.</p>
    {#if darf && tagMail}
      <p class="mt-1 mb-0">Legen Sie eines an, zum Beispiel „Shop-Eröffnung“. Danach bekommen Sie den Code für Ihre Website.</p>
      <Button class="mt-3" onclick={() => oeffnen(null)}><Plus size={16} aria-hidden="true" />Neues Formular</Button>
    {:else if darf}
      <p class="mt-1 mb-0">Jedes Formular setzt einen Tag. Legen Sie zuerst unter <a class="underline underline-offset-2" href={href('/tags')}>Tags</a> einen an.</p>
    {/if}
  </div>
{:else}
  <ul class="inhalt-ein m-0 flex list-none flex-col gap-2 p-0">
    {#each ways as w (w.id)}
      <li class="flex flex-col gap-3 rounded-xl border p-4 sm:flex-row sm:items-center sm:justify-between">
        <div class="min-w-0">
          <span class="block font-medium [overflow-wrap:anywhere]">{w.name}</span>
          <span class="block text-sm text-muted-foreground">
            Setzt den Tag <a class="underline underline-offset-2" href={href(`/empfaenger?tag=${w.tag_id}`)}>„{w.tag_name}“</a>
            · {w.confirmation_mail ? 'mit Bestätigungs-Mail' : 'ohne Bestätigungs-Mail'}{w.turnstile ? ' · mit Sicherheitsprüfung' : ''}
          </span>
        </div>
        <div class="flex shrink-0 gap-2">
          <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`Code für „${w.name}“ anzeigen`} onclick={() => oeffnen(w, 'code')}>Code anzeigen</Button>
          {#if darf}
            <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`„${w.name}“ bearbeiten`} onclick={() => oeffnen(w)}>Bearbeiten</Button>
          {/if}
        </div>
      </li>
    {/each}
  </ul>
{/if}

<Dialog.Root bind:open={offen}>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl">
    {#if schritt === 'code' && gewaehlt}
      <Dialog.Header>
        <Dialog.Title>Code für „{gewaehlt.name}“</Dialog.Title>
        <Dialog.Description>
          Fügen Sie diesen Code an der Stelle Ihrer Website ein, an der das Formular stehen soll. Nach dem Absenden sieht die Person
          {gewaehlt.confirmation_mail ? 'den Hinweis auf die Bestätigungs-Mail' : 'gleich eine Bestätigung'} direkt auf Ihrer Seite.
        </Dialog.Description>
      </Dialog.Header>
      <Textarea id="formular-code" class="h-64 font-mono text-xs [field-sizing:fixed]" readonly value={gewaehlt.snippet} aria-label="Code für die Website" />
      <Dialog.Footer>
        <Button onclick={kopieren}>{kopiert ? 'Kopiert' : 'Code kopieren'}</Button>
      </Dialog.Footer>
    {:else if schritt === 'loeschen' && gewaehlt}
      <Dialog.Header>
        <Dialog.Title>Formular „{gewaehlt.name}“ löschen?</Dialog.Title>
        <Dialog.Description>
          Wo der Code eingebaut ist, kann sich danach niemand mehr eintragen. Der Tag „{gewaehlt.tag_name}“ und alle Einträge bleiben.
        </Dialog.Description>
      </Dialog.Header>
      {#if dialogFehler}<Meldung>{dialogFehler}</Meldung>{/if}
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (schritt = 'bearbeiten')}>Abbrechen</Button>
        <Button variant="destructive" disabled={laeuft} onclick={() => senden(`ways/${gewaehlt!.id}/delete`)}>{laeuft ? 'Wird gelöscht …' : 'Löschen'}</Button>
      </Dialog.Footer>
    {:else}
      <form onsubmit={speichern} novalidate class="grid gap-4">
        <Dialog.Header>
          <Dialog.Title>{schritt === 'neu' ? 'Neues Formular' : 'Formular bearbeiten'}</Dialog.Title>
        </Dialog.Header>
        <Feld id="formular-name" titel="Name" hinweis="Nur für Sie; erscheint als Herkunft beim Eintrag." fehler={feldFehler.name}>
          <Input id="formular-name" class="h-10" maxlength={100} autocomplete="off" required bind:value={name} aria-invalid={feldFehler.name ? 'true' : undefined} aria-describedby="formular-name-hinweis" />
        </Feld>
        <Feld id="formular-tag" titel="Tag" hinweis="Den bekommt, wer sich einträgt. Ob eine Bestätigungs-Mail rausgeht und was darin steht, stellen Sie beim Tag ein." fehler={feldFehler.tag_id}>
          <select id="formular-tag" class="feld-auswahl h-10 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={tagId} aria-describedby="formular-tag-hinweis">
            {#each tags as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
          </select>
        </Feld>
        <div class="flex flex-col gap-1.5">
          <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
            <span id="formular-turnstile-titel" class="text-sm font-medium">Sicherheitsprüfung (Cloudflare Turnstile)</span>
            <span class="flex items-center gap-2">
              <Switch.Root
                id="formular-turnstile"
                bind:checked={turnstile}
                aria-labelledby="formular-turnstile-titel"
                aria-describedby="formular-turnstile-hinweis"
                class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none data-[state=checked]:bg-primary"
              >
                <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
              </Switch.Root>
              <span class="w-8 text-sm" aria-hidden="true">{turnstile ? 'An' : 'Aus'}</span>
            </span>
          </div>
          <p id="formular-turnstile-hinweis" class="m-0 text-xs text-muted-foreground">
            {turnstile ? 'Vor dem Absenden prüft Cloudflare unauffällig, ob ein Mensch das Formular ausfüllt. Das Geheimnis dazu steht in den Einstellungen.' : 'Ohne Prüfung schützt nur ein verstecktes Feld vor Programmen.'}
          </p>
        </div>
        {#if turnstile}
          <Feld id="formular-sitekey" titel="Websiteschlüssel von Turnstile" hinweis="Steht in Cloudflare unter Turnstile bei Ihrer Website." fehler={feldFehler.turnstile_site_key}>
            <Input id="formular-sitekey" class="h-10 font-mono" maxlength={100} autocomplete="off" bind:value={siteKey} aria-invalid={feldFehler.turnstile_site_key ? 'true' : undefined} aria-describedby="formular-sitekey-hinweis" />
          </Feld>
        {/if}
        {#if dialogFehler}<Meldung>{dialogFehler}</Meldung>{/if}
        <Dialog.Footer class={schritt === 'bearbeiten' ? 'sm:justify-between' : ''}>
          {#if schritt === 'bearbeiten'}
            <Button type="button" variant="destructive" onclick={() => { dialogFehler = null; schritt = 'loeschen'; }}>Löschen</Button>
          {/if}
          <div class="flex flex-col-reverse gap-2 sm:flex-row">
            <Button type="button" variant="outline" onclick={() => (offen = false)}>Abbrechen</Button>
            <Button type="submit" disabled={laeuft || !name.trim() || !tagId}>{laeuft ? 'Wird gespeichert …' : schritt === 'neu' ? 'Anlegen' : 'Speichern'}</Button>
          </div>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>
