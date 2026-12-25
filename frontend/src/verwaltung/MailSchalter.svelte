<script lang="ts">
  import { Switch } from 'bits-ui';

  // Schalter „Bestätigungs-Mail“ (Anmeldeseite und je Formular). Der Hilfetext sagt, was der gewählte Stand bedeutet.
  let { id, title = 'Bestätigungs-Mail', enabled = $bindable(), enabledHint, disabledHint, an = $bindable(true), wenn_an, wenn_aus }: {
    id: string; title?: string; enabled?: boolean; enabledHint?: string; disabledHint?: string;
    an?: boolean; wenn_an?: string; wenn_aus?: string;
  } = $props();
  const checked = $derived(enabled ?? an);
</script>

<div class="flex flex-col gap-1.5">
  <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
    <span id="{id}-titel" class="text-sm font-medium">{title}</span>
    <span class="flex items-center gap-2">
      <Switch.Root
        {id}
        {checked}
        onCheckedChange={(value) => {
          if (enabled === undefined) an = value;
          else enabled = value;
        }}
        aria-labelledby="{id}-titel"
        aria-describedby="{id}-hinweis"
        class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none data-[state=checked]:bg-primary"
      >
        <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
      </Switch.Root>
      <span class="w-8 text-sm" aria-hidden="true"><span class="laden-wert">{checked ? 'An' : 'Aus'}</span></span>
    </span>
  </div>
  <p id="{id}-hinweis" class="m-0 text-xs text-muted-foreground"><span class="laden-wert">{checked ? (enabledHint ?? wenn_an) : (disabledHint ?? wenn_aus)}</span></p>
</div>
