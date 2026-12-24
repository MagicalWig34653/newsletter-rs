<script lang="ts">
  // Changing pages without an empty moment (card C2E11FB9): the page that is open stays as it is until the next one has
  // its content, at the latest after PATIENCE, then with its placeholder (Laden.svelte). Nothing moves.
  import { tick, untrack, type Snippet } from 'svelte';
  import { app, arrival, dropOldReads } from './api.svelte';

  let { page }: { page: Snippet<[string]> } = $props();

  /** Longer than this is noticeably slow: then the next page shows up while it is still loading. */
  const PATIENCE = 500;
  let id = 0;
  // The page on screen and, during a change, the next one (mounted unseen).
  let views = $state.raw([{ id: 0, path: app.pfad }]);
  /** Where each page was left, for Back and Forward. */
  const positions = new Map<string, number[]>();

  $effect.pre(() => {
    const path = app.pfad;
    untrack(() => {
      // Always a new one, also back to the page on screen: its own reads are given up by now.
      if (views[views.length - 1].path !== path) views = [views[0], { id: ++id, path }];
    });
  });

  // The page just put on screen: its buttons appear at once, without a transition from unseen.
  let fresh = $state(false);

  const loading = (node: Element) => !!node.querySelector('[data-loading]');
  // The window scrolls, or on a laptop the list inside the page (`.page-scroll`).
  const parts = (node: Element) => [...node.querySelectorAll('.page-scroll')];
  const scrolled = (node: Element) => [window.scrollY, ...parts(node).map((part) => part.scrollTop)];
  function scroll(node: Element, [y = 0, ...inner]: number[]) {
    window.scrollTo(0, y);
    parts(node).forEach((part, i) => (part.scrollTop = inner[i] ?? 0));
  }

  async function show(node: Element) {
    const [old, next] = views;
    positions.set(old.path, scrolled(node.previousElementSibling!));
    const at = (arrival.back && positions.get(next.path)) || [];
    fresh = true;
    views = [next];
    dropOldReads();
    requestAnimationFrame(() => requestAnimationFrame(() => (fresh = false)));
    await tick();
    const anchor = location.hash && document.getElementById(location.hash.slice(1));
    if (anchor) return anchor.scrollIntoView({ block: 'center' });
    scroll(node, at);
    // Shown while still loading: the old position exists only once the content is there.
    if (!at.some(Boolean) || !loading(node)) return;
    const left = String(scrolled(node));
    const later = new MutationObserver(() => {
      if (loading(node)) return;
      later.disconnect();
      // Not if the person has scrolled in the meantime.
      if (node.isConnected && (String(scrolled(node)) === left || scrolled(node).every((v) => !v))) scroll(node, at);
    });
    later.observe(node, { childList: true, subtree: true });
  }

  /** Waits for the next page to have its content, then puts it on screen. */
  function settle(node: Element) {
    if (views.length < 2) return; // the first page
    const done = () => {
      stop();
      void show(node);
    };
    const check = () => {
      if (!loading(node) && node.isConnected) done();
    };
    const watch = new MutationObserver(check);
    const timer = setTimeout(done, PATIENCE);
    let stopped = false;
    const stop = () => {
      stopped = true;
      watch.disconnect();
      clearTimeout(timer);
    };
    watch.observe(node, { childList: true, subtree: true });
    void tick().then(() => stopped || check());
    return { destroy: stop };
  }
</script>

{#each views as view (view.id)}
  <div class={['page-view', view.id !== views[0].id && 'page-pending', view.id === views[0].id && fresh && 'just-shown']} inert={views.length > 1} use:settle>
    {@render page(view.path)}
  </div>
{/each}
