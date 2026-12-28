<script lang="ts">
  // One colour of a look: the system's colour picker, and "Standard" to take the choice back.
  let { id, label, value, fallback = '#000000', onchange }: { id: string; label: string; value: string | undefined; fallback?: string; onchange: (v: string | undefined) => void } = $props();
</script>

<div class="flex min-h-9 items-center justify-between gap-2">
  <label for={id} class="text-sm">{label}</label>
  <span class="flex items-center gap-2">
    {#if value}
      <button type="button" class="cursor-pointer border-0 bg-transparent p-1 pointer-coarse:min-h-11 pointer-coarse:min-w-11 text-xs text-muted-foreground underline" onclick={() => onchange(undefined)} aria-label="{label}: Standard">Standard</button>
    {:else}
      <span class="text-xs text-muted-foreground">Standard</span>
    {/if}
    <input {id} type="color" class="h-9 pointer-coarse:h-11 w-11 cursor-pointer rounded-md border bg-background p-1" value={value ?? fallback} oninput={(e) => onchange(e.currentTarget.value)} />
  </span>
</div>
