<script lang="ts">
  // One medium (concept view M.2) with link, description, file (replace/restore, M.7) and delete (M.6).
  import { onMount } from 'svelte';
  import { ArrowLeft, Copy, ExternalLink, FileText, RotateCcw, Trash2, Upload } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import * as Dialog from '$lib/components/ui/dialog';
  import { anfrage, app, datum, geheZu as navigate, href, zeit } from '../api.svelte';
  import { encodeFile, isPdf, MAX_DESCRIPTION, noun, reduction, size, type AppearanceUses, type MediaUse, type MediumDetail } from '../media';
  import Feld from '../Feld.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import { askBeforeLeaving } from '../leave-guard';

  let { id }: { id: string } = $props();

  let medium = $state<MediumDetail | null>(null);
  let error = $state<string | null>(null);
  let missing = $state(false);
  let description = $state('');
  let busy = $state<'description' | 'replace' | 'restore' | 'delete' | null>(null);
  let notice = $state<{ art: 'ok' | 'fehler'; text: string; where: 'description' | 'file' } | null>(null);
  let copied = $state(false);
  let input = $state<HTMLInputElement>();

  // Both questions name the newsletters the server reports.
  let question = $state<'replace' | 'delete' | null>(null);
  let pending: { filename: string; data: string } | null = null;
  let usedIn = $state<MediaUse[]>([]);
  let hidden = $state(0);
  let appearance = $state<AppearanceUses>({});
  let used = $derived(usedIn.length > 0 || hidden > 0 || !!(appearance.logo || appearance.symbol || appearance.link_preview));
  let questionError = $state<string | null>(null);

  type Refusal = AppearanceUses & { confirm_needed?: boolean; used_in?: MediaUse[]; hidden?: number };

  const unsaved = () => !!medium && description.trim() !== medium.alt_text;
  askBeforeLeaving(unsaved);

  function show(m: MediumDetail) {
    // Replacing or restoring the file keeps a description typed and not yet saved.
    const typed = unsaved();
    medium = m;
    if (!typed) description = m.alt_text;
    copied = false;
  }

  async function load() {
    error = null;
    const r = await anfrage<MediumDetail>('GET', `media/${Number(id)}`);
    if (r.status === 200) show(r.daten);
    else {
      missing = r.status === 404;
      error = missing ? 'Diese Datei gibt es nicht (mehr).' : r.fehler;
    }
  }
  onMount(load);

  const usedDrafts = (m: MediumDetail) => m.used_in.some((u) => !u.sent);
  const useState = (u: MediaUse) =>
    !u.sent ? 'Entwurf' : u.finished_at ? `verschickt am ${datum(u.finished_at)}` : u.status === 'paused' ? 'angehalten' : 'im Versand';
  const hiddenText = (n: number) => `${n === 1 ? 'Ein weiterer Newsletter' : `${n} weitere Newsletter`}, für die Sie keinen Zugang haben`;

  async function copy() {
    try {
      await navigator.clipboard.writeText(medium!.link);
      copied = true;
    } catch {
      // Without clipboard access: select it, the person copies it.
      (document.getElementById('medium-link') as HTMLInputElement | null)?.select();
    }
  }

  async function saveDescription(e: SubmitEvent) {
    e.preventDefault();
    busy = 'description';
    notice = null;
    const r = await anfrage<MediumDetail>('POST', `media/${medium!.id}/alt-text`, { alt_text: description.trim() });
    busy = null;
    if (r.status === 200) {
      show(r.daten);
      notice = { art: 'ok', text: 'Gespeichert.', where: 'description' };
    } else notice = { art: 'fehler', text: r.fehler ?? '', where: 'description' };
  }

  async function replace(confirm: boolean) {
    if (!pending) return;
    busy = 'replace';
    notice = questionError = null;
    const r = await anfrage<MediumDetail & Refusal>('POST', `media/${medium!.id}/replace`, { ...pending, confirm });
    busy = null;
    if (r.status === 200) {
      question = null;
      pending = null;
      show(r.daten);
      notice = {
        art: 'ok',
        text: `Ersetzt. Der Link ist gleich geblieben.${usedDrafts(r.daten) ? ` Schicken Sie für Entwürfe mit diesem ${noun(r.daten)} die Test-Mail neu.` : ''}`,
        where: 'file',
      };
    } else if (r.daten.confirm_needed) {
      usedIn = r.daten.used_in ?? [];
      hidden = r.daten.hidden ?? 0;
      appearance = {};
      question = 'replace';
    } else if (question) questionError = r.fehler;
    else notice = { art: 'fehler', text: r.fehler ?? '', where: 'file' };
  }

  async function chosen() {
    const file = input?.files?.[0];
    if (input) input.value = '';
    if (!file) return;
    notice = null;
    const encoded = await encodeFile(file);
    if ('error' in encoded) {
      notice = { art: 'fehler', text: encoded.error, where: 'file' };
      return;
    }
    pending = { filename: file.name, data: encoded.data };
    await replace(false);
  }

  async function restore() {
    busy = 'restore';
    notice = null;
    const r = await anfrage<MediumDetail>('POST', `media/${medium!.id}/restore`);
    busy = null;
    if (r.status === 200) {
      show(r.daten);
      notice = { art: 'ok', text: 'Die frühere Fassung ist zurück. Der Link ist gleich geblieben.', where: 'file' };
    } else notice = { art: 'fehler', text: r.fehler ?? '', where: 'file' };
  }

  function askDelete() {
    usedIn = medium!.used_in;
    hidden = medium!.hidden;
    appearance = medium!;
    questionError = null;
    question = 'delete';
  }

  async function remove() {
    busy = 'delete';
    questionError = null;
    const filename = medium!.filename;
    const r = await anfrage<Refusal>('POST', `media/${medium!.id}/delete`, { confirm: used });
    busy = null;
    // The image is gone, so is what was typed about it.
    if (r.status === 200) description = medium!.alt_text;
    if (r.status === 200) navigate(`/media?deleted=${encodeURIComponent(filename)}`);
    else if (r.daten.confirm_needed) {
      // Used since the page was loaded: ask again, now naming them.
      usedIn = r.daten.used_in ?? [];
      hidden = r.daten.hidden ?? 0;
      appearance = r.daten;
    } else questionError = r.fehler;
  }
</script>

<a class="page-back mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/media')}><ArrowLeft size={16} aria-hidden="true" />Alle Medien</a>

{#if error}
  <h1 class="mb-4">Bild</h1>
  <Ladefehler text={error} erneut={load} endgueltig={missing} />
{:else if !medium}
  <Laden form="kacheln">
    <div class="grid gap-4 lg:grid-cols-2">
      <Skeleton class="aspect-[4/3] w-full" />
      <div class="flex flex-col gap-4">
        <Skeleton class="h-28 w-full" />
        <Skeleton class="h-32 w-full" />
        <Skeleton class="h-24 w-full" />
      </div>
    </div>
  </Laden>
{:else}
  {@const pdf = isPdf(medium)}
  {@const word = noun(medium)}
  <div class="inhalt-ein">
    <h1 class="mb-4 break-all">{medium.filename}</h1>
    <div class="grid items-start gap-4 lg:grid-cols-2">
      <div class="flex justify-center rounded-xl border bg-muted p-2">
        {#if pdf}
          <div class="flex min-h-64 w-full flex-col items-center justify-center gap-3 text-muted-foreground">
            <FileText size={72} aria-hidden="true" />
            <span class="text-sm">PDF · {size(medium.bytes)}</span>
            <Button variant="outline" class="h-10" href={medium.preview} target="_blank" rel="noopener"><ExternalLink size={16} aria-hidden="true" />PDF ansehen</Button>
          </div>
        {:else}
          <img src={medium.preview} alt={medium.alt_text} width={medium.width} height={medium.height} class="h-auto max-h-[70vh] w-auto max-w-full object-contain" />
        {/if}
      </div>

      <div class="flex min-w-0 flex-col gap-4">
        <section class="flex flex-col gap-2 rounded-xl border p-4" aria-labelledby="link-title">
          <h2 id="link-title" class="m-0 text-base">Link für die Mail</h2>
          <div class="flex flex-wrap gap-2">
            <Input id="medium-link" readonly value={medium.link} aria-label="Link zum {word}" class="h-10 min-w-0 flex-1 basis-56" onfocus={(e) => e.currentTarget.select()} />
            <Button class="h-10" onclick={copy}><Copy size={16} aria-hidden="true" />{copied ? 'Kopiert' : 'Link kopieren'}</Button>
          </div>
          {#if !medium.own_address}
            <p class="m-0 text-xs text-muted-foreground">
              Der Link läuft über die Adresse dieses Systems.{#if app.darf('kunde.verwalten')}{' '}Eine eigene richten Sie unter <a class="underline" href={href('/domains-and-website')}>Domains & Website</a> ein.{/if}
            </p>
          {/if}
        </section>

        {#if !pdf}
        <section class="rounded-xl border p-4" aria-labelledby="description-title">
          <h2 id="description-title" class="mt-0 mb-2 text-base">Beschreibung</h2>
          {#if !medium.alt_text}<p class="mt-0 mb-2 text-sm"><StatusLabel status="failed" word="Beschreibung fehlt." /></p>{/if}
          {#if medium.can_edit}
            <form class="flex flex-col items-start gap-2" onsubmit={saveDescription}>
              <div class="w-full">
                <Feld id="medium-description" titel="Was ist zu sehen?" hinweis="Wird vorgelesen und erscheint, wenn das Bild nicht lädt.">
                  <Textarea id="medium-description" bind:value={description} maxlength={MAX_DESCRIPTION} rows={2} aria-describedby="medium-description-hinweis" />
                </Feld>
              </div>
              <Button type="submit" variant="outline" class="h-10" disabled={busy !== null || description.trim() === medium.alt_text}>Speichern</Button>
            </form>
          {:else if medium.alt_text}
            <p class="m-0 text-sm">{medium.alt_text}</p>
          {/if}
          {#if notice?.where === 'description'}<div class="mt-2"><Meldung art={notice.art}>{notice.text}</Meldung></div>{/if}
        </section>
        {/if}

        <section class="flex flex-col gap-2 rounded-xl border p-4" aria-labelledby="file-title">
          <h2 id="file-title" class="m-0 text-base">Datei</h2>
          <p class="m-0 text-sm text-muted-foreground">
            {pdf ? 'PDF' : `${medium.width} × ${medium.height} Pixel`} · {size(medium.bytes)} · seit {datum(medium.created_at)}
          </p>
          {#if medium.original}<p class="m-0 text-sm text-muted-foreground">Hochgeladen als {medium.original.format}, {medium.original.width} × {medium.original.height} Pixel, {size(medium.original.bytes)}. {reduction(medium).notes.join(' ')}</p>{/if}
          {#if medium.first_frame_only}<p class="m-0 text-sm"><StatusLabel status="warning" word="Die Animation war größer als 1 MB, übernommen ist nur das erste Bild. Eine kleinere Datei bleibt animiert." /></p>{/if}
          {#if medium.can_edit && medium.locked}
            <Meldung art="info">Ersetzen und Löschen sind gesperrt: Diese Datei steckt auch in Newslettern, die Sie nicht bearbeiten dürfen. Ändern kann es, wer alle diese Newsletter bearbeiten darf.</Meldung>
          {:else if medium.can_edit}
            <input bind:this={input} type="file" accept={pdf ? 'application/pdf' : 'image/*'} class="sr-only" tabindex="-1" aria-label="Neue Datei" onchange={chosen} />
            <Button variant="outline" class="h-10 self-start" disabled={busy !== null} onclick={() => input?.click()}>
              <Upload size={16} aria-hidden="true" />{busy === 'replace' ? 'Wird ersetzt …' : 'Ersetzen'}
            </Button>
            <p class="m-0 text-xs text-muted-foreground">Ersetzen tauscht die Datei aus, der Link bleibt derselbe.</p>
            {#if medium.previous}
              <div class="mt-1 flex flex-col items-start gap-2 border-t pt-3">
                <p class="m-0 text-sm text-muted-foreground">
                  Frühere Fassung ({pdf ? '' : `${medium.previous.width} × ${medium.previous.height}, `}{size(medium.previous.bytes)}), verfügbar bis {datum(medium.previous.expires_at)}.
                </p>
                <Button variant="outline" class="h-auto min-h-10 whitespace-normal" disabled={busy !== null} onclick={restore}>
                  <RotateCcw size={16} aria-hidden="true" />Frühere Fassung zurückholen
                </Button>
              </div>
            {/if}
          {/if}
          {#if notice?.where === 'file'}<Meldung art={notice.art}>{notice.text}</Meldung>{/if}
        </section>

        <section class="rounded-xl border p-4" aria-labelledby="fetches-title">
          <h2 id="fetches-title" class="mt-0 mb-2 text-base">Abrufe</h2>
          {#if !medium.fetches.total}
            <p class="m-0 text-sm text-muted-foreground">Keine Abrufe. Sobald jemand {pdf ? 'den Link zum PDF öffnet' : 'ein Bild in einer Mail anzeigen lässt'}, steht hier die Zahl.</p>
          {:else}
            {@const days = medium.fetches.per_day}
            {@const top = Math.max(...days.map((d) => d.count))}
            <p class="m-0 text-sm">
              <strong>{medium.fetches.total.toLocaleString('de-DE')}</strong> {medium.fetches.total === 1 ? 'Abruf' : 'Abrufe'} insgesamt, zuletzt am {zeit(medium.fetches.last_at)}
            </p>
            <div
              class="mt-3 flex h-16 items-end gap-0.5"
              role="img"
              aria-label={`Abrufe je Tag in den letzten 30 Tagen, am meisten ${top} an einem Tag`}
            >
              {#each days as day (day.day)}
                <div
                  class="min-h-px flex-1 rounded-t-sm {day.count ? 'bg-chart-1' : 'bg-muted'}"
                  style="height: {day.count ? Math.max(6, (day.count / top) * 100) : 1}%"
                  title="{datum(day.day)}: {day.count}"
                ></div>
              {/each}
            </div>
            <div class="mt-1 flex justify-between text-xs text-muted-foreground"><span>vor 30 Tagen</span><span>heute</span></div>
          {/if}
          <p class="mt-3 mb-0 text-xs text-muted-foreground">
            {#if pdf}
              Ein Abruf heißt nicht, dass jemand gelesen hat: Mail-Programme prüfen Links auch vorab, und dieselbe Person kann mehrfach zählen. Wer das PDF abgerufen hat, sehen Sie nicht.
            {:else}
              Ein Abruf ist kein Öffnen: Mail-Programme laden Bilder auch vorab oder gar nicht, und dieselbe Person kann mehrfach zählen. Wer ein Bild abgerufen hat, sehen Sie nicht.
            {/if}
          </p>
        </section>

        <section class="rounded-xl border p-4" aria-labelledby="uses-title">
          <h2 id="uses-title" class="mt-0 mb-2 text-base">Verwendet in</h2>
          {#if medium.link_preview}<p class="mt-0 mb-2 text-sm">Bild der Vorschau beim Teilen von Links. <a class="underline" href={href('/settings/branding')}>Ändern</a></p>{/if}
          {#if medium.logo}<p class="mt-0 mb-2 text-sm">Logo in den E-Mails und auf den Seiten für Leser. <a class="underline" href={href('/settings/branding')}>Ändern</a></p>{/if}
          {#if medium.symbol}<p class="mt-0 mb-2 text-sm">Symbol der Seiten für Leser. <a class="underline" href={href('/settings/branding')}>Ändern</a></p>{/if}
          {#if !medium.used_in.length && !medium.hidden}
            {#if !medium.logo && !medium.symbol && !medium.link_preview}<p class="m-0 text-sm text-muted-foreground">Noch in keinem Newsletter.</p>{/if}
          {:else}
            <ul class="m-0 flex list-none flex-col gap-1 p-0 text-sm">
              {#each medium.used_in as use (use.id)}
                <li class="flex flex-wrap justify-between gap-x-3">
                  <a class="underline" href={href(`${use.sent ? '/campaigns' : '/drafts'}/${use.id}`)}>{use.subject || 'Ohne Betreff'}</a>
                  <span class="text-muted-foreground">{useState(use)}</span>
                </li>
              {/each}
              {#if medium.hidden}<li class="text-muted-foreground">{hiddenText(medium.hidden)}</li>{/if}
            </ul>
          {/if}
        </section>

        {#if medium.can_edit && !medium.locked}
          <Button variant="outline" class="h-10 self-start text-destructive" disabled={busy !== null} onclick={askDelete}><Trash2 size={16} aria-hidden="true" />Löschen</Button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<Dialog.Root
  bind:open={() => question !== null, (value) => {
    if (!value) {
      question = null;
      pending = null;
    }
  }}
>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg">
    <Dialog.Header>
      <Dialog.Title>{question === 'replace' ? `${medium ? noun(medium) : 'Bild'} in verschickten Mails ersetzen?` : `${medium ? noun(medium) : 'Bild'} löschen?`}</Dialog.Title>
      <Dialog.Description>
        {#if question === 'replace'}
          {medium && isPdf(medium) ? 'Das PDF ist in verschickten Mails verlinkt. Auch dort führt der Link dann zur neuen Datei, manchmal erst am nächsten Tag.' : 'Das Bild steckt in verschickten Mails. Auch dort erscheint dann das neue Bild, in manchen Mail-Programmen erst am nächsten Tag.'}
        {:else if usedIn.length || hidden || appearance.logo}
          Die Datei wird verwendet. Nach dem Löschen fehlt sie dort, auch in schon verschickten Mails. Das lässt sich nicht rückgängig machen.
        {:else if used}
          Die Datei wird verwendet. Das Löschen lässt sich nicht rückgängig machen.
        {:else}
          Der Link funktioniert dann nicht mehr. Das lässt sich nicht rückgängig machen.
        {/if}
      </Dialog.Description>
    </Dialog.Header>

    {#if used}
      <ul class="m-0 flex list-disc flex-col gap-1 pl-5">
        {#each usedIn.filter((u) => question === 'delete' || u.sent) as use (use.id)}
          <li>„{use.subject || 'Ohne Betreff'}“ <span class="text-muted-foreground">({useState(use)})</span></li>
        {/each}
        {#if hidden}<li class="text-muted-foreground">{hiddenText(hidden)}</li>{/if}
        {#if appearance.logo}<li>Logo in den E-Mails und auf den Seiten für Leser</li>{/if}
        {#if appearance.symbol}<li>Symbol der Seiten für Leser <span class="text-muted-foreground">(danach wieder der Anfangsbuchstabe)</span></li>{/if}
        {#if appearance.link_preview}<li>Vorschaubild beim Teilen von Links {#if !appearance.logo} <span class="text-muted-foreground">(danach wieder das Logo, falls gewählt)</span>{/if}</li>{/if}
      </ul>
    {/if}
    {#if question === 'replace'}
      <p class="m-0 text-muted-foreground">
        Die bisherige Fassung bleibt 30 Tage zum Zurückholen erhalten. Sollen die verschickten Mails unverändert bleiben, laden Sie die neue Datei stattdessen unter „Medien“ eigens hoch.
      </p>
    {/if}
    {#if questionError}<Meldung>{questionError}</Meldung>{/if}

    <Dialog.Footer>
      <Button
        variant="outline"
        class="h-10"
        onclick={() => {
          question = null;
          pending = null;
        }}>{question === 'replace' ? 'Abbrechen' : 'Behalten'}</Button
      >
      {#if question === 'replace'}
        <Button class="h-10" disabled={busy !== null} onclick={() => replace(true)}>Trotzdem ersetzen</Button>
      {:else}
        <Button variant="destructive" class="h-10" disabled={busy !== null} onclick={remove}>{used ? 'Trotzdem löschen' : 'Löschen'}</Button>
      {/if}
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
