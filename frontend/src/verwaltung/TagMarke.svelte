<script lang="ts">
  // A tag on an address; `entfernen`: with a cross to remove it. The newsletter carries the envelope.
  import { Mail, X } from '@lucide/svelte';
  import { statusWords } from './status-words';
  let { name, entfernen, gesperrt = false, newsletter = false, state = 'active' }: { name: string; entfernen?: () => void; gesperrt?: boolean; newsletter?: boolean; state?: 'active' | 'waiting' | 'unsubscribed' } = $props();
  const look = {
    active: 'border bg-muted',
    waiting: 'border border-dashed border-muted-foreground/60',
    unsubscribed: 'border border-dashed text-muted-foreground',
  };
</script>

<span class="inline-flex min-h-6 max-w-full items-center gap-1 rounded-sm px-2.5 text-xs font-medium {look[state]}">
  {#if newsletter}<Mail size={12} class="shrink-0" aria-label="Newsletter" />{/if}
  <span class="min-w-0 break-words" class:line-through={state === 'unsubscribed'}>{name}</span>
  {#if state === 'waiting'}<span class="whitespace-nowrap">· {statusWords.pending}</span>{/if}
  {#if state === 'unsubscribed'}<span>{statusWords.unsubscribed}</span>{/if}
  {#if entfernen}
    <!-- A larger hit area than the sign, without making the badge taller. -->
    <button type="button" class="-my-2 -mr-2.5 inline-flex size-10 shrink-0 pointer-coarse:w-11 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:text-foreground disabled:opacity-50 md:size-8" aria-label={`Tag „${name}“ entfernen`} disabled={gesperrt} onclick={entfernen}>
      <X size={14} aria-hidden="true" />
    </button>
  {/if}
</span>
