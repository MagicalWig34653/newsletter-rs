<script lang="ts">
  // Page „Medien“: all images of the customer as tiles (concept views M.1 and M.5).
  import { onMount } from 'svelte';
  import { Upload } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Skeleton } from '$lib/components/ui/skeleton';
  import { anfrage, app, href, zahl } from '../api.svelte';
  import { newsletters, size, type ListedMedium } from '../media';
  import Kopf from '../Kopf.svelte';
  import Laden from '../Laden.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Meldung from '../Meldung.svelte';
  import MediaUpload from '../MediaUpload.svelte';

  type List = { media: ListedMedium[]; used_bytes: number; own_address: boolean; can_edit: boolean };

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

<Kopf titel="Medien" text="Bilder für Ihre Mails, jedes mit einem festen Link zum Einfügen.">
  {#snippet aktionen()}
    <!-- Without media the button stands below, at the explanation; here it keeps its room, so nothing moves. -->
    {#if app.darf('versand.bearbeiten')}
      <Button class={list && !list.media.length ? 'invisible transition-none' : ''} onclick={() => (uploading = true)}><Upload size={16} aria-hidden="true" />Hochladen</Button>
    {/if}
  {/snippet}
</Kopf>

<!-- Only what is known before the list arrives stands above it. -->
{#if deleted}<div class="mb-3"><Meldung art="ok">„{deleted}“ ist gelöscht.</Meldung></div>{/if}
{#if !app.darf('versand.bearbeiten')}
  <p class="text-sm text-muted-foreground">Sie dürfen Bilder ansehen und ihren Link kopieren, aber nichts hochladen oder ändern.</p>
{/if}

<div class="page-scroll">
  {#if error}
    <Ladefehler text="Die Medien konnten nicht geladen werden." erneut={load} />
  {:else if !list}
    <Laden form="kacheln">
      <p class="mt-0 mb-3 text-sm"><span class="laden-wert">8 Bilder · 1,2 MB belegt</span></p>
      <ul class="m-0 grid list-none grid-cols-2 gap-3 p-0 md:grid-cols-3 xl:grid-cols-4">
        {#each { length: 8 }, i (i)}
          <li class="flex min-w-0 flex-col gap-1.5 rounded-xl border p-2">
            <Skeleton class="aspect-[4/3] w-full" />
            <span class="truncate text-sm font-medium"><span class="laden-wert">bild.jpg</span></span>
            <span class="text-xs"><span class="laden-wert">800 × 600 · 120 KB</span></span>
            <span class="text-xs"><span class="laden-wert">Noch nicht verwendet</span></span>
            <span class="text-xs"><span class="laden-wert">Keine Abrufe</span></span>
          </li>
        {/each}
      </ul>
    </Laden>
  {:else if list.media.length === 0}
    <p class="invisible mt-0 mb-3 text-sm" aria-hidden="true">0 Bilder</p>
    <div class="rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0 font-medium text-foreground">Noch keine Medien.</p>
      {#if list.can_edit}
        <p class="mt-1 mb-0">Laden Sie ein Bild hoch und fügen Sie seinen Link in eine Mail ein. Fotos, die Sie dem Assistenten im Chat schicken, erscheinen auch hier.</p>
        <Button class="mt-3" onclick={() => (uploading = true)}><Upload size={16} aria-hidden="true" />Hochladen</Button>
      {/if}
    </div>
  {:else}
    <div>
      <p class="mt-0 mb-3 text-sm text-muted-foreground">{zahl(list.media.length)} {list.media.length === 1 ? 'Bild' : 'Bilder'} · {size(list.used_bytes)} belegt</p>
      <ul class="m-0 grid list-none grid-cols-2 gap-3 p-0 md:grid-cols-3 xl:grid-cols-4">
        {#each list.media as medium (medium.id)}
          <li class="min-w-0">
            <a href={href(`/media/${medium.id}`)} class="list-row flex h-full flex-col gap-1.5 rounded-xl border p-2 text-foreground no-underline">
              <span class="relative flex aspect-[4/3] items-center justify-center overflow-hidden rounded-lg bg-muted">
                <img src={medium.preview} alt={medium.alt_text} loading="lazy" class="size-full object-contain" />
                <!-- On the picture, so every tile has the same height as its placeholder. -->
                {#if !medium.alt_text}<span class="absolute bottom-1.5 left-1.5 rounded-sm border border-warn/40 bg-warn-soft px-2 py-0.5 text-xs text-warn">Beschreibung fehlt</span>{/if}
              </span>
              <span class="truncate text-sm font-medium" title={medium.filename}>{medium.filename}</span>
              <span class="text-xs text-muted-foreground">{medium.width} × {medium.height} · {size(medium.bytes)}</span>
              <span class="text-xs text-muted-foreground">{medium.uses ? `In ${newsletters(medium.uses)}` : 'Noch nicht verwendet'}</span>
              <span class="text-xs text-muted-foreground">{medium.fetches_total ? `${medium.fetches_total.toLocaleString('de-DE')} ${medium.fetches_total === 1 ? 'Abruf' : 'Abrufe'}` : 'Keine Abrufe'}</span>
            </a>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
  <!-- Below the list: whether it shows is only known with the list, and above it would push the tiles down. -->
  {#if list && !list.own_address}
    <div class="mt-3">
      <Meldung art="info">
        Die Links laufen über die Adresse dieses Systems.
        {#if app.darf('einstellungen.lesen')}
          Für Links über Ihre eigene Adresse richten Sie in den <a class="underline" href={href('/settings/signup#link-address')}>Einstellungen</a> die „Adresse in E-Mails“ ein.
        {:else}
          Eine eigene Adresse richtet eine Person mit Zugang zu den Einstellungen ein.
        {/if}
      </Meldung>
    </div>
  {/if}
</div>

<MediaUpload bind:open={uploading} onclose={load} />
