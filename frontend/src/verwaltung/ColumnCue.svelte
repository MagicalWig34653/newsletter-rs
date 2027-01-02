<script lang="ts">
  // Says that a scrolling column has something out of sight, and takes the person there. It stands in its own row
  // next to the column, so it never covers any of it. With `up`: shown while `watch` is above the edge, never while
  // there is no such part. Without: shown while the column goes on below.
  import { ChevronDown, ChevronUp } from '@lucide/svelte';

  let { target, up = false, watch, label = 'Mehr darunter' }: { target: HTMLElement | undefined; up?: boolean; watch?: HTMLElement; label?: string } =
    $props();
  let shown = $state(false);

  $effect(() => {
    const el = target;
    if (!el) return;
    const part = watch;
    const check = () => {
      // Only a column that scrolls on its own; on narrow screens the page scrolls and shows this itself.
      shown =
        getComputedStyle(el).overflowY === 'auto' &&
        (up ? !!part && part.getBoundingClientRect().top < el.getBoundingClientRect().top - 1 : el.scrollHeight - el.scrollTop - el.clientHeight > 4);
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

  function go() {
    const behavior = matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth';
    if (up) target?.scrollTo({ top: 0, behavior });
    else target?.scrollBy({ top: target.clientHeight * 0.8, behavior });
  }
</script>

{#if shown}
  <button type="button" class="flex w-full shrink-0 max-lg:min-h-11 cursor-pointer items-center justify-center gap-1 border-0 {up ? 'border-b' : 'border-t'} bg-muted/50 px-2 py-0.5 text-xs text-balance font-medium text-muted-foreground hover:text-foreground" onclick={go}>
    {label}
    {#if up}<ChevronUp size={14} class="shrink-0" aria-hidden="true" />{:else}<ChevronDown size={14} class="shrink-0" aria-hidden="true" />{/if}
  </button>
{/if}
