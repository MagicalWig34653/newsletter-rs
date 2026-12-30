<script lang="ts">
  import StatusLabel from './StatusLabel.svelte';

  let { removed = false, blocked, setUp }: { removed?: boolean; blocked: boolean; setUp: boolean } = $props();
  const mark = $derived(removed ? 'neutral' : blocked ? 'blocked' : setUp ? 'ok' : 'unchecked');
  const word = $derived(removed ? 'entfernt' : blocked ? 'gesperrt' : setUp ? 'aktiv' : 'noch nicht eingerichtet');
</script>

<span data-testid="person-status">
  <StatusLabel status={mark} {word} class="min-h-5 text-[13px] font-medium" />
</span>
