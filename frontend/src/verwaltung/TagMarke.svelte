<script lang="ts">
  // Ein Tag an einer Adresse; `entfernen`: mit Kreuz zum Abnehmen. Der Newsletter trägt den Umschlag.
  import { Mail, X } from '@lucide/svelte';
  let { name, entfernen, gesperrt = false, newsletter = false, state = 'active' }: { name: string; entfernen?: () => void; gesperrt?: boolean; newsletter?: boolean; state?: 'active' | 'waiting' | 'unsubscribed' } = $props();
  const look = {
    active: 'border bg-muted',
    waiting: 'border border-dashed border-amber-600/70 text-amber-800 dark:border-amber-400/70 dark:text-amber-300',
    unsubscribed: 'border border-dashed text-muted-foreground',
  };
</script>

<span class="inline-flex min-h-6 max-w-full items-center gap-1 rounded-full px-2.5 text-xs font-medium {look[state]}">
  {#if newsletter}<Mail size={12} class="shrink-0" aria-label="Newsletter" />{/if}
  <span class="min-w-0 break-words" class:line-through={state === 'unsubscribed'}>{name}</span>
  {#if state === 'waiting'}<span class="whitespace-nowrap">· wartet</span>{/if}
  {#if state === 'unsubscribed'}<span>abgemeldet</span>{/if}
  {#if entfernen}
    <!-- Größere Trefffläche als das Zeichen, ohne die Marke höher zu machen. -->
    <button type="button" class="-my-2 -mr-2.5 inline-flex size-10 shrink-0 pointer-coarse:w-11 cursor-pointer items-center justify-center rounded-full text-muted-foreground hover:text-foreground disabled:opacity-50 md:size-8" aria-label={`Tag „${name}“ entfernen`} disabled={gesperrt} onclick={entfernen}>
      <X size={14} aria-hidden="true" />
    </button>
  {/if}
</span>
