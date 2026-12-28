<script lang="ts">
  import { fonts, type Font } from './blocks';

  let { id, value, onchange }: { id: string; value: Font | undefined; onchange: (v: Font | undefined) => void } = $props();
</script>

<div class="flex min-h-9 items-center justify-between gap-2">
  <label for={id} class="text-sm">Schrift</label>
  <select {id} class="h-9 pointer-coarse:h-11 rounded-md border bg-background px-2 text-sm" value={value ?? ''} onchange={(e) => onchange((e.currentTarget.value || undefined) as Font | undefined)}>
    <option value="">Standard</option>
    {#each fonts as [v, l] (v)}<option value={v}>{l}</option>{/each}
  </select>
</div>
