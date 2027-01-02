<script lang="ts">
  // Page „Medien“: all images and PDFs of the customer as tiles (concept views M.1 and M.5).
  import { onMount } from 'svelte';
  import { FileText, Upload } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { anfrage, app, href, zahl } from '../api.svelte';
  import { isPdf, isStorageFull, size, usedFor, type ListedMedium, type StorageUse } from '../media';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import MediaUpload from '../MediaUpload.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import StorageBar from '../StorageBar.svelte';

  type List = StorageUse & { media: ListedMedium[]; own_address: boolean; can_edit: boolean };

  let list = $state<List | null>(null);
  let error = $state<string | null>(null);
  let uploading = $state(false);
  const deleted = new URLSearchParams(app.suche).get('deleted');

  async function load() {
    error = null;
    const r = await anfrage<List>('GET', 'media');
    if (r.status === 200) list = r.daten;
    else error = r.fehler;
  }
  onMount(load);
</script>

<Kopf titel="Medien" text="Bilder und PDFs für Ihre Mails, jedes mit einem festen Link zum Einfügen.">
  {#snippet aktionen()}
    <!-- Without media the button stands below, at the explanation. -->
    {#if list?.can_edit && list.media.length}
      <Button disabled={isStorageFull(list)} onclick={() => (uploading = true)}><Upload size={16} aria-hidden="true" />Hochladen</Button>
    {/if}
  {/snippet}
</Kopf>

{#if deleted && list}<div class="mb-3"><Meldung art="ok">„{deleted}“ ist gelöscht.</Meldung></div>{/if}
{#if list && !list.can_edit}
  <p class="text-sm text-muted-foreground">Sie dürfen Bilder und PDFs ansehen und ihren Link kopieren, aber nichts hochladen oder ändern.</p>
{/if}
{#if list && !list.own_address}
  <div class="mb-3">
    <Meldung art="info">
      Die Links laufen über die Adresse dieses Systems.
      {#if app.darf('kunde.verwalten')}
        Für Links über Ihre eigene Adresse richten Sie unter <a class="underline" href={href('/domains-and-website')}>Domains & Website</a> die „Adresse in E-Mails“ ein.
      {:else}
        Eine eigene Adresse richtet ein, wer den Newsletter verwaltet.
      {/if}
    </Meldung>
  </div>
{/if}

{#if !error}<StorageBar storage={list} canEdit={list?.can_edit} />{/if}

<div class="page-scroll">
  {#if error}
    <Ladefehler text="Die Medien konnten nicht geladen werden." erneut={load} />
  {:else if !list}
    <Laden form="kacheln">
      <div class="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
        {#each { length: 8 }, i (i)}
          <div class="flex flex-col gap-2 rounded-xl border p-2">
            <Skeleton class="aspect-[4/3] w-full" />
            <Skeleton class="h-4 w-3/4" />
            <Skeleton class="h-3 w-1/2" />
          </div>
        {/each}
      </div>
    </Laden>
  {:else if list.media.length === 0}
    <div class="inhalt-ein rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0 font-medium text-foreground">Noch keine Medien.</p>
      {#if list.can_edit}
        <p class="mt-1 mb-0">Laden Sie ein Bild oder PDF hoch und verlinken Sie es in einer Mail. Fotos, die Sie dem Assistenten im Chat schicken, erscheinen auch hier.</p>
        <Button class="mt-3" disabled={isStorageFull(list)} onclick={() => (uploading = true)}><Upload size={16} aria-hidden="true" />Hochladen</Button>
      {/if}
    </div>
  {:else}
    <div class="inhalt-ein">
      <p class="mt-0 mb-3 text-sm text-muted-foreground">{zahl(list.media.length)} {list.media.length === 1 ? 'Datei' : 'Dateien'}</p>
      <ul class="m-0 grid list-none grid-cols-2 gap-3 p-0 md:grid-cols-3 xl:grid-cols-4">
        {#each list.media as medium (medium.id)}
          <li class="min-w-0">
            <a href={href(`/media/${medium.id}`)} class="list-row flex h-full flex-col gap-1.5 rounded-xl border p-2 text-foreground no-underline">
              <span class="flex aspect-[4/3] items-center justify-center overflow-hidden rounded-lg bg-muted">
                {#if isPdf(medium)}
                  <FileText size={48} class="text-muted-foreground" aria-hidden="true" />
                {:else}
                  <img src={medium.preview} alt={medium.alt_text} loading="lazy" class="size-full object-contain" />
                {/if}
              </span>
              <span class="truncate text-sm font-medium" title={medium.filename}>{medium.filename}</span>
              <span class="text-xs text-muted-foreground">{isPdf(medium) ? 'PDF' : `${medium.width} × ${medium.height}`} · {size(medium.bytes)}</span>
              <span class="text-xs text-muted-foreground">{usedFor(medium)}</span>
              <span class="text-xs text-muted-foreground">{medium.fetches_total ? `${medium.fetches_total.toLocaleString('de-DE')} ${medium.fetches_total === 1 ? 'Abruf' : 'Abrufe'}` : 'Keine Abrufe'}</span>
              {#if !medium.alt_text && !isPdf(medium)}<StatusLabel status="failed" word="Beschreibung fehlt" class="self-start text-[13px]" />{/if}
            </a>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<MediaUpload bind:open={uploading} onclose={load} />
