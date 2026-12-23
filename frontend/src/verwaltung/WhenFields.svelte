<script lang="ts">
  import type { Snippet } from 'svelte';
  // "Now" or "later, on … at …" (German time); used before the release and for changing a planned send.
  import { Input } from '$lib/components/ui/input';
  import { pastTime, type SendTime } from './send-time';

  let { value = $bindable(), nowLabel = 'Jetzt', disabled = false, lead }: { value: SendTime; nowLabel?: string; disabled?: boolean; lead?: Snippet } = $props();
</script>

<fieldset class="m-0 flex min-w-0 flex-col gap-2 border-0 p-0" {disabled}>
  <!-- One line, beside the code field where there is one: the draft has no height to spare at 1280×800. -->
  <legend class="sr-only">Wann versenden?</legend>
  <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
    {@render lead?.()}
    <label class="flex min-h-6 items-center gap-2 text-sm"><input type="radio" value="now" bind:group={value.when} />{nowLabel}</label>
    <label class="flex min-h-6 items-center gap-2 text-sm"><input type="radio" value="later" bind:group={value.when} />Später</label>
  </div>
  {#if value.when === 'later'}
    <div class="grid grid-cols-[6fr_5fr] gap-2">
      <Input type="date" aria-label="Tag" bind:value={value.day} />
      <Input type="time" aria-label="Uhrzeit" bind:value={value.time} />
    </div>
    {#if pastTime(value)}<p class="m-0 text-sm text-destructive" role="alert">Diese Zeit ist schon vorbei. Bitte eine spätere wählen.</p>{/if}
  {/if}
</fieldset>
