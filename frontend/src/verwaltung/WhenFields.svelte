<script lang="ts">
  // "Now" or "on … at …" (German time); used before the release and for changing a planned send.
  import { Input } from '$lib/components/ui/input';
  import { pastTime, type SendTime } from './send-time';

  let { value = $bindable(), nowLabel = 'Jetzt', disabled = false }: { value: SendTime; nowLabel?: string; disabled?: boolean } = $props();
</script>

<fieldset class="m-0 flex min-w-0 flex-col border-0 p-0" {disabled}>
  <legend class="mb-0.5 p-0 text-sm font-medium">Wann versenden?</legend>
  <!-- Side by side on the computer: the column below the editor has no height to spare at 1280×800. -->
  <div class="flex flex-col xl:flex-row xl:flex-wrap xl:gap-x-4">
    <label class="flex min-h-6 items-center gap-2 text-sm"><input type="radio" value="now" bind:group={value.when} />{nowLabel}</label>
    <label class="flex min-h-6 items-center gap-2 text-sm"><input type="radio" value="later" bind:group={value.when} />Am … um … Uhr</label>
  </div>
  {#if value.when === 'later'}
    <div class="mt-1 grid grid-cols-[6fr_5fr] gap-2">
      <Input type="date" aria-label="Tag" bind:value={value.day} />
      <Input type="time" aria-label="Uhrzeit" bind:value={value.time} />
    </div>
    {#if pastTime(value)}<p class="m-0 mt-1 text-sm text-destructive" role="alert">Diese Zeit ist schon vorbei. Bitte eine spätere wählen.</p>{/if}
  {/if}
</fieldset>
