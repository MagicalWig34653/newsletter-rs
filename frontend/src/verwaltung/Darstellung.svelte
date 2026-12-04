<script lang="ts">
  import { Monitor, Moon, Sun } from '@lucide/svelte';
  import * as Dialog from '$lib/components/ui/dialog';
  import { thema, type Darstellung } from './api.svelte';

  let { open = $bindable(false) }: { open: boolean } = $props();

  const wahl: { id: Darstellung; titel: string; icon: typeof Sun }[] = [
    { id: 'system', titel: 'System', icon: Monitor },
    { id: 'hell', titel: 'Hell', icon: Sun },
    { id: 'dunkel', titel: 'Dunkel', icon: Moon },
  ];
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Darstellung</Dialog.Title>
      <Dialog.Description>Gilt nur in diesem Browser.</Dialog.Description>
    </Dialog.Header>
    <fieldset class="m-0 border-0 p-0">
      <legend class="mb-2 text-sm font-medium">Farbschema</legend>
      <div class="grid grid-cols-3 gap-2">
        {#each wahl as w (w.id)}
          <button
            type="button"
            class="flex min-h-11 items-center justify-center gap-2 rounded-md border px-3 text-sm hover:bg-muted aria-pressed:border-brand aria-pressed:bg-brand-soft"
            aria-pressed={thema.wahl === w.id}
            onclick={() => thema.setzen(w.id)}
          >
            <w.icon size={16} aria-hidden="true" />{w.titel}
          </button>
        {/each}
      </div>
    </fieldset>
  </Dialog.Content>
</Dialog.Root>
