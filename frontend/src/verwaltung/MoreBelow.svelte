<script lang="ts">
  // Says that a scrolling column goes on below its edge, and takes the person there. It stands in its own row under
  // the column, so it never covers any of it.
  import { ChevronDown } from '@lucide/svelte';

  let { target }: { target: HTMLElement | undefined } = $props();
  let more = $state(false);

  $effect(() => {
    const el = target;
    if (!el) return;
    const check = () => {
      // Only a column that scrolls on its own; on narrow screens the page scrolls and shows this itself.
      more = getComputedStyle(el).overflowY === 'auto' && el.scrollHeight - el.scrollTop - el.clientHeight > 4;
    };
    const size = new ResizeObserver(check);
    size.observe(el);
    const content = new MutationObserver(check);
    content.observe(el, { childList: true, subtree: true, characterData: true, attributes: true });
    el.addEventListener('scroll', check, { passive: true });
    check();
    return () => {
      size.disconnect();
      content.disconnect();
      el.removeEventListener('scroll', check);
    };
  });
</script>

{#if more}
  <button type="button" class="draft-more flex w-full shrink-0 cursor-pointer items-center justify-center gap-1 border-0 border-t bg-muted/50 py-0.5 text-xs font-medium text-muted-foreground hover:text-foreground" onclick={() => target?.scrollBy({ top: target.clientHeight * 0.8, behavior: 'smooth' })}>
    Mehr darunter<ChevronDown size={14} aria-hidden="true" />
  </button>
{/if}
