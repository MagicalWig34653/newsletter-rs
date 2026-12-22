<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { href } from '../api.svelte';
  let { titel, text }: { titel: string; text: string } = $props();
</script>

<div class="max-w-xl">
  <h1>{titel}</h1>
  <p class="text-muted-foreground">{text}</p>
  <Button variant="outline" href={href('/account')}>Eigene Rechte ansehen</Button>
</div>
