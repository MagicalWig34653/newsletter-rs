<script lang="ts">
  import { statusColors, statusIcons } from './status-marks';

  let { status, size = 20, class: className = '' }: { status: string; size?: number; class?: string } = $props();
  const mark = $derived(Object.hasOwn(statusIcons, status) ? statusIcons[status] : undefined);
</script>

{#if mark}<mark.icon {size} class="shrink-0 {statusColors[mark.tone]} {className}" data-status-tone={mark.tone} aria-hidden="true" />{/if}
