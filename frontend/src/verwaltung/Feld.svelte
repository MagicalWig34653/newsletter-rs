<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Label } from '$lib/components/ui/label';
  // Beschriftetes Feld mit Hinweis und Fehlermeldung (über aria-describedby verknüpft).
  let {
    id,
    label,
    hint,
    error,
    titel,
    hinweis,
    fehler,
    children,
  }: { id: string; label?: string; hint?: string; error?: string | null; titel?: string; hinweis?: string; fehler?: string | null; children: Snippet } = $props();
</script>

<div class="flex flex-col gap-1.5">
  <Label for={id}>{label ?? titel}</Label>
  {@render children()}
  {#if hint ?? hinweis}<p id="{id}-hinweis" class="m-0 text-xs text-muted-foreground">{hint ?? hinweis}</p>{/if}
  {#if error ?? fehler}<p id="{id}-fehler" class="m-0 text-sm text-destructive" role="alert">{error ?? fehler}</p>{/if}
</div>
