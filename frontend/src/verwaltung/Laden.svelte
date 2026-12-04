<script lang="ts">
  let { text = 'Wird geladen …' }: { text?: string } = $props();
</script>

<p class="text-sm text-muted-foreground" role="status">{text}</p>
