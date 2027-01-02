<script lang="ts">
  // Storage of the newsletter above its media (card 18296090): a bar, a yellow hint from 90 % on, and what to do when
  // full. While the list loads, its place is already taken, so nothing jumps.
  import { Skeleton } from '$lib/components/ui/skeleton';
  import Meldung from './Meldung.svelte';
  import StatusIcon from './StatusIcon.svelte';
  import { app } from './api.svelte';
  import { fullStorageText, isStorageFull, size, type StorageUse } from './media';

  let { storage, canEdit = false }: { storage: StorageUse | null; canEdit?: boolean } = $props();
  const percent = $derived(storage ? Math.min(100, Math.floor((storage.used_bytes / storage.storage_limit_bytes) * 100)) : 0);
  const full = $derived(!!storage && isStorageFull(storage));
  const near = $derived(!!storage && !full && storage.used_bytes >= 0.9 * storage.storage_limit_bytes);
  const text = $derived(storage ? `${size(storage.used_bytes)} von ${size(storage.storage_limit_bytes)} belegt` : '');
  const remedy = 'Löschen Sie Bilder oder PDFs, die „Noch nicht verwendet“ sind';
</script>

<div class="mb-3 grid gap-2" data-testid="storage">
  {#if !storage}
    <Skeleton class="h-5 w-full" />
    <Skeleton class="h-2 w-full rounded-full" />
  {:else}
    <div class="flex flex-wrap items-baseline justify-between gap-x-3 text-sm">
      <span class="font-medium">Speicher</span>
      <span class="text-muted-foreground">{text}</span>
    </div>
    <div role="meter" aria-label="Belegter Speicher" aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent} aria-valuetext={text} class="h-2 overflow-hidden rounded-full bg-muted">
      <!-- A sliver stays visible as soon as anything is stored. -->
      <div class="h-full rounded-full {full ? 'bg-(--danger)' : near ? 'bg-amber-400' : 'bg-(--on)'}" style:width="{percent}%" style:min-width={storage.used_bytes ? '0.5rem' : '0'}></div>
    </div>
    {#if full}
      <Meldung>{fullStorageText(canEdit, app.sitzung?.superadmin ?? false)}</Meldung>
    {:else if near}
      <div role="status" class="flex items-start gap-2.5 rounded-lg border border-amber-400 bg-amber-100 px-3.5 py-2.5 text-sm dark:border-amber-600 dark:bg-amber-950">
        <StatusIcon status="warning" size={16} class="mt-0.5" />
        <div class="min-w-0 wrap-anywhere">{canEdit ? `Der Speicher ist fast voll. ${remedy}.` : 'Der Speicher ist fast voll.'}</div>
      </div>
    {/if}
  {/if}
</div>
