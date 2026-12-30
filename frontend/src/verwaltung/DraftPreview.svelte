<script lang="ts">
  // The top of the saved mail, scaled down. The server sends it with a policy that loads nothing; scripts cannot run.
  let { id, subject }: { id: number; subject: string } = $props();
  const WIDTH = 600;
  let width = $state(0);
  let height = $state(0);
  let failed = $state(false);
  // A frame reports "load" for an error page too; only the preview itself carries the mark.
  function check(e: Event) {
    failed = !(e.currentTarget as HTMLIFrameElement).contentDocument?.querySelector('meta[name="mail-thumbnail"]');
  }
  const scale = $derived(width / WIDTH);
</script>

<!-- Decoration beside the subject in words: hidden from screen readers, so the entry is read as its subject. -->
<span aria-hidden="true" class="relative block size-full overflow-hidden rounded-lg border {failed ? 'bg-muted' : 'bg-white dark:brightness-90'}" bind:clientWidth={width} bind:clientHeight={height}>
  {#if failed}
    <span class="flex size-full items-center justify-center overflow-hidden bg-muted p-2 text-center text-sm font-semibold text-foreground [overflow-wrap:anywhere]" data-testid="preview-failed">
      <span class="line-clamp-3">{subject}</span>
    </span>
  {:else if scale > 0}
    <iframe
      class="pointer-events-none absolute top-0 left-0 origin-top-left border-0"
      style:width="{WIDTH}px"
      style:height="{height / scale}px"
      style:transform="scale({scale})"
      src="/admin/thumbnail/{id}"
      title="Vorschau: {subject}"
      sandbox="allow-same-origin"
      loading="lazy"
      tabindex="-1"
      onload={check}
    ></iframe>
  {/if}
</span>
