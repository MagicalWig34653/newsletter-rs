<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Label } from '$lib/components/ui/label';
  // Beschriftetes Feld mit Hinweis und Fehlermeldung (über aria-describedby verknüpft).
  let {
    id,
    titel,
    hinweis,
    fehler,
    children,
  }: { id: string; titel: string; hinweis?: string; fehler?: string | null; children: Snippet } = $props();
</script>

<div class="flex flex-col gap-1.5">
  <Label for={id}>{titel}</Label>
  {@render children()}
  {#if hinweis}<p id="{id}-hinweis" class="m-0 text-xs text-muted-foreground">{hinweis}</p>{/if}
  {#if fehler}<p id="{id}-fehler" class="m-0 text-sm text-destructive" role="alert">{fehler}</p>{/if}
</div>
