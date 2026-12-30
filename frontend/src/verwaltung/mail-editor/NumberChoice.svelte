<script lang="ts">
  // One size in pixels or percent; empty means "Standard".
  let { id, label, value, min = 0, max = 255, onchange }: { id: string; label: string; value: number | undefined; min?: number; max?: number; onchange: (v: number | undefined) => void } = $props();

  function read(raw: string) {
    const n = Math.round(Number(raw));
    // A half-typed number ("1" on the way to "14") waits until it is allowed.
    if (raw === '') onchange(undefined);
    else if (n >= min && n <= max) onchange(n);
  }
</script>

<div class="flex min-h-9 items-center justify-between gap-2">
  <label for={id} class="text-sm">{label}</label>
  <input {id} type="number" inputmode="numeric" {min} {max} placeholder="Standard" class="h-9 pointer-coarse:h-11 w-24 rounded-md border bg-background px-2 text-sm" value={value ?? ''} oninput={(e) => read(e.currentTarget.value)} />
</div>
