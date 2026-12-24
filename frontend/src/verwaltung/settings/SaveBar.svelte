<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import Meldung from '../Meldung.svelte';
  import type { CategoryForm } from './form.svelte';

  let { form, children }: { form: CategoryForm; children?: Snippet } = $props();
</script>

<div class="grid gap-3">
  {#if form.message}<Meldung art={form.message.art}>{form.message.text}</Meldung>{/if}
  <div class="flex flex-wrap items-center gap-3">
    <Button type="submit" disabled={form.running}>Speichern</Button>
    {@render children?.()}
    {#if form.dirty}<span class="text-sm font-medium text-warn" role="status">Ungespeicherte Änderungen</span>{/if}
  </div>
</div>
