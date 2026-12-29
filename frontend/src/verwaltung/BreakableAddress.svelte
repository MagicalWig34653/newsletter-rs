<script lang="ts">
  // A web address that wraps only after a slash, never inside a word.
  let { url }: { url: string } = $props();
  const parts = $derived(url.split(/(?<=[^/]\/)(?!\/)/));
</script>

<span class="wrap-break-word">{#each parts as part, i (i)}{part}<wbr />{/each}</span>
