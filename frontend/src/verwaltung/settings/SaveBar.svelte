<script lang="ts">
  import type { Snippet } from 'svelte';
  import { Button } from '$lib/components/ui/button';
  import Meldung from '../Meldung.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import type { CategoryForm } from './form.svelte';

  let {
    form,
    children,
    fields = [],
    formId,
  }: {
    form: CategoryForm;
    children?: Snippet;
    /** Fields that show their error themselves; it is not repeated here. */
    fields?: string[];
    /** When the button stands outside its form. */
    formId?: string;
  } = $props();
  const atField = $derived(form.message?.art === 'fehler' && fields.some((f) => form.message!.text.startsWith(f)));
</script>

<div class="grid gap-3">
  {#if form.message}<Meldung art={form.message.art}>{atField ? 'Noch nicht gespeichert. Bitte den Hinweis beim Feld beachten.' : form.message.text}</Meldung>{/if}
  <div class="flex flex-wrap items-center gap-3">
    <Button type="submit" form={formId} disabled={form.running}>Speichern</Button>
    {@render children?.()}
    {#if form.dirty}<span class="text-sm font-medium" role="status"><StatusLabel status="warning" word="Ungespeicherte Änderungen" /></span>{/if}
  </div>
</div>
