<script lang="ts">
  import StatusIcon from './StatusIcon.svelte';

  let {
    status,
    word,
    size = 16,
    class: className = '',
  }: { status: string; word: string; size?: number; class?: string } = $props();
</script>

<span class="inline-flex min-w-0 items-baseline gap-1.5 align-middle text-foreground {className}" style:--status-size="{size}px">
  <StatusIcon {status} {size} class="mt-[calc((1lh_-_var(--status-size))/2)] self-start" /><span class="min-w-0 wrap-anywhere">{word}</span>
</span>
