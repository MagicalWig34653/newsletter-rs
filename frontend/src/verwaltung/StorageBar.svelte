<script lang="ts">
  // Storage of the newsletter above its media (card 18296090): a bar, a warning from 90 % on, and what to do when full.
  import Meldung from './Meldung.svelte';
  import { isStorageFull, size, type StorageUse } from './media';

  let { storage, canEdit }: { storage: StorageUse; canEdit: boolean } = $props();
  const percent = $derived(Math.min(100, Math.floor((storage.used_bytes / storage.storage_limit_bytes) * 100)));
  const full = $derived(isStorageFull(storage));
  const near = $derived(!full && storage.used_bytes >= 0.9 * storage.storage_limit_bytes);
  const text = $derived(`${size(storage.used_bytes)} von ${size(storage.storage_limit_bytes)} belegt`);
</script>

<div class="mb-3 grid gap-2" data-testid="storage">
  <div class="flex flex-wrap items-baseline justify-between gap-x-3 text-sm">
    <span class="font-medium">Speicher</span>
    <span class="text-muted-foreground">{text}</span>
  </div>
  <div role="meter" aria-label="Belegter Speicher" aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent} aria-valuetext={text} class="h-2 overflow-hidden rounded-full bg-muted">
    <!-- A sliver stays visible as soon as anything is stored. -->
    <div class="h-full rounded-full {full ? 'bg-(--danger)' : near ? 'bg-(--status-pending)' : 'bg-(--on)'}" style:width="{percent}%" style:min-width={storage.used_bytes ? '0.5rem' : '0'}></div>
  </div>
  {#if full}
    <Meldung>Der Speicher ist voll.{#if canEdit}&#32;Löschen Sie Bilder oder PDFs, die „Noch nicht verwendet“ sind, dann geht das Hochladen wieder.{/if}</Meldung>
  {:else if near}
    <Meldung art="warnung">Der Speicher ist fast voll.{#if canEdit}&#32;Löschen Sie Bilder oder PDFs, die „Noch nicht verwendet“ sind.{/if}</Meldung>
  {/if}
</div>
