<script lang="ts">
  // Lies over a preview frame until its document is there, so the frame is never seen empty. The page change waits for
  // it like for any other content (`data-loading`).
  import { Skeleton } from '$lib/components/ui/skeleton';

  let { text }: { text: string } = $props();
</script>

<div class="absolute inset-0 overflow-hidden rounded-lg bg-background" aria-hidden="true" data-testid="platzhalter">
  <div class="flex flex-col gap-4 p-5">
    <Skeleton class="h-5 w-2/5" />
    <Skeleton class="h-24 w-full" />
    <Skeleton class="h-3 w-full" />
    <Skeleton class="h-3 w-4/5" />
    <Skeleton class="h-10 w-1/2" />
  </div>
</div>
<p class="sr-only" role="status" data-loading>{text}</p>
