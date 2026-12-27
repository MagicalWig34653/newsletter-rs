<script lang="ts">
  // Status of a recipient: a coloured symbol. In a list only the symbol, the word shows beside it on hover, tap and
  // keyboard focus and is read as „Status: …“. `withWord` (page of one address): symbol and word together.
  // `unsubscribed` (list): an undeliverable address that also unsubscribed shows both symbols.
  import StatusIcon from './StatusIcon.svelte';
  import { statusMarks } from './status-marks';

  let {
    status,
    unzustellbar = false,
    unsubscribed = false,
    withWord = false,
  }: { status: string; unzustellbar?: boolean; unsubscribed?: boolean; withWord?: boolean } = $props();
  const key = $derived(unzustellbar ? 'undeliverable' : status);
  const both = $derived(unzustellbar && unsubscribed);
  const word = $derived((statusMarks[key]?.word ?? status) + (both ? ' · abgemeldet' : ''));

  let hovered = $state(false);
  let focused = $state(false);
  let tapped = $state(false);
  const open = $derived(hovered || focused || tapped);
  let root = $state<HTMLElement>();
  function close() {
    hovered = focused = tapped = false;
  }
</script>

<svelte:window
  onkeydown={(e) => open && e.key === 'Escape' && close()}
  onpointerdown={(e) => tapped && !root?.contains(e.target as Node) && (tapped = false)}
/>

{#if withWord}
  <span class="inline-flex h-6 items-center gap-2 align-middle text-sm whitespace-nowrap">
    <StatusIcon status={key} />{word}
  </span>
{:else}
  <!-- Target 44×36 px; the negative margins keep the row as high as a line of text and the symbol flush left. -->
  <span
    bind:this={root}
    role="presentation"
    class="relative z-10 -my-1.5 inline-flex shrink-0 align-middle {both ? '-ml-[3px]' : '-ml-[13px]'}"
    onpointerenter={(e) => e.pointerType === 'mouse' && (hovered = true)}
    onpointerleave={(e) => e.pointerType === 'mouse' && (hovered = false)}
  >
    <!-- „status-mark“: exempt from the 44 px minimum height of touch buttons (verwaltung.css). -->
    <button
      type="button"
      class="status-mark flex h-9 w-11 cursor-default items-center justify-center gap-0.5 rounded-md"
      aria-label={'Status: ' + word}
      onclick={(e) => {
        // Keyboard activation has no pointer: the word is already there through the focus.
        if (e.detail) tapped = !tapped;
      }}
      onfocus={(e) => (focused = e.currentTarget.matches(':focus-visible'))}
      onblur={() => (focused = tapped = false)}
    >
      <StatusIcon status={key} />{#if both}<StatusIcon status="unsubscribed" />{/if}
    </button>
    {#if open}
      <!-- The padding bridges to the button, so the pointer can rest on the word. -->
      <span class="absolute top-1/2 left-full -translate-y-1/2 pl-0.5" data-testid="status-word" aria-hidden="true">
        <span class="block rounded-md border bg-popover px-2 py-1 text-xs whitespace-nowrap text-popover-foreground shadow-(--float-shadow)">{word}</span>
      </span>
    {/if}
  </span>
{/if}
