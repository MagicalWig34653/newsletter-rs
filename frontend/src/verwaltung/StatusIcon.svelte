<script lang="ts">
  import { statusMarks } from './status-marks';

  let { status }: { status: string } = $props();
  const mark = $derived(statusMarks[status]);
</script>

{#if mark}<mark.icon size={20} class="shrink-0 {mark.tone}" aria-hidden="true" />{/if}
