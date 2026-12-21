<script lang="ts">
  // Small picture of a template: its mail in a frame of normal mail width, scaled down. The frame has an empty
  // `sandbox` (no script, no forms) and cannot be clicked, so the card around it stays the target.
  let { id, name }: { id: number; name: string } = $props();
</script>

<div class="template-thumb relative h-44 overflow-hidden rounded-lg border bg-white" aria-hidden="true">
  <iframe
    title={`Vorschau der Vorlage ${name}`}
    src={`/verwaltung/api/templates/${id}/preview`}
    sandbox=""
    referrerpolicy="no-referrer"
    tabindex="-1"
    loading="lazy"
    class="pointer-events-none absolute top-0 left-0 block h-[24.5rem] w-[222.3%] origin-top-left scale-[0.45] border-0 bg-white"
  ></iframe>
</div>
