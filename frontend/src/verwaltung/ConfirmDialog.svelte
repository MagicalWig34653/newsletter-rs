<script lang="ts">
  // Question before something with consequences; the buttons name what happens.
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';

  let { open = $bindable(false), title, text, action, variant = 'destructive', onconfirm }: { open: boolean; title: string; text: string; action: string; variant?: 'default' | 'destructive'; onconfirm: () => void } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Content class="sm:max-w-md" data-testid="confirm">
    <Dialog.Header>
      <Dialog.Title>{title}</Dialog.Title>
      <Dialog.Description class="break-words">{text}</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
      <Button type="button" {variant} onclick={() => { onconfirm(); open = false; }}>{action}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
