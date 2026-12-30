<script lang="ts">
  // Question before something with consequences; the buttons name what happens.
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';

  // `highlight`: a part of the text that stands out, for example the name the question is about.
  let { open = $bindable(false), title, text, action, variant = 'destructive', highlight = '', onconfirm }: { open: boolean; title: string; text: string; action: string; variant?: 'default' | 'destructive'; highlight?: string; onconfirm: () => void } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md" data-testid="confirm">
    <Dialog.Header>
      <Dialog.Title>{title}</Dialog.Title>
      <Dialog.Description class="wrap-anywhere">{#if highlight && text.includes(highlight)}{text.slice(0, text.indexOf(highlight))}<strong class="text-foreground">{highlight}</strong>{text.slice(text.indexOf(highlight) + highlight.length)}{:else}{text}{/if}</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
      <Button type="button" {variant} onclick={() => { onconfirm(); open = false; }}>{action}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
