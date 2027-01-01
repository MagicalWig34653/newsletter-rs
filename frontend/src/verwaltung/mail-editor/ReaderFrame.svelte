<script lang="ts">
  // The fixed frame of a mail or page to readers around one's own blocks (card F5B8A6DB): logo at the top edge,
  // footer below, both as they go out. Neither can be edited; a tap says where to change it.
  import type { Snippet } from 'svelte';
  import { app, href } from '../api.svelte';
  // No `style` attributes here or in the footer HTML: the page's security policy blocks them.
  import { mailPart } from './mail-part';
  import type { CanvasFrame } from '../signupMails';

  /** `own`: logo and footer are blocks of this page. */
  let { frame, page, own = false, children }: { frame: CanvasFrame; page: boolean; own?: boolean; children: Snippet } = $props();

  let hint = $state<'logo' | 'foot' | null>(null);
  // The mail's own rule: up to a 480 px window (a card of 456 px) the insets shrink from 48 to 24 px.
  let cardWidth = $state(0);
  const side = $derived(cardWidth > 456 ? 48 : 24);
  /** The footer's words stay readable for screen readers; its sample links are not reachable by keyboard. */
  const words = (node: HTMLElement, html: string) => {
    const part = mailPart(node, html);
    const unreachable = () => node.querySelectorAll('a').forEach((a) => (a.tabIndex = -1));
    unreachable();
    return { update: (next: string) => (part.update(next), unreachable()) };
  };
  /** The hint stands below the tapped part, which may end below the screen: bring it into view. */
  const reveal = (node: HTMLElement) => {
    const behavior = matchMedia('(prefers-reduced-motion: reduce)').matches ? 'instant' : 'smooth';
    node.scrollIntoView({ block: 'nearest', behavior });
  };
  const tap = 'absolute inset-0 cursor-help rounded-md border-0 bg-transparent p-0 focus-visible:ring-3 focus-visible:ring-[#0054a3] focus-visible:ring-inset active:bg-black/5';
  const hints = $derived(own ? { logo: { text: 'Das Logo ändern Sie unter „Gestalten“.', to: '' }, foot: { text: 'Den Fuß ändern Sie unter „Gestalten“.', to: '' } } : {
    logo: { text: 'Das Logo ändern Sie unter „Einstellungen“ → „Branding“.', to: '/settings/branding' },
    // Without a logo there is nothing to tap at the top, so the footer says where to choose one.
    foot: { text: `Kontaktdaten, Impressum und Datenschutz ändern Sie unter „Einstellungen“ → „Kontakt und Rechtliches“.${frame.logo ? '' : ' Ein Logo wählen Sie unter „Branding“.'}`, to: '/settings/contact' },
  });
</script>

{#snippet note(part: 'logo' | 'foot')}
  {#if hint === part}
    <!-- The margin keeps it clear of the bar with "Übernehmen" at the lower edge of a phone. -->
    <p use:reveal class="m-0 scroll-mb-28 border-y border-[#bfdbfe] bg-[#eff6ff] px-3 py-2 text-sm text-[#1e3a8a]" role="status">
      {hints[part].text}
      {#if hints[part].to && app.darf('einstellungen.lesen')}<a class="frame-link inline-flex min-h-7 items-center underline underline-offset-2" href={href(hints[part].to)}>Zu den Einstellungen</a>{/if}
    </p>
  {/if}
{/snippet}

<div role="presentation" bind:clientWidth={cardWidth}>
  {#if frame.logo}
    <div role="listitem">
      <div class="relative flex" style:padding-left="{frame.logo.width / 2}px" data-testid="frame-logo">
        <img class="block" src={frame.logo.src} alt={frame.logo.alt} width={frame.logo.width} height={frame.logo.height} />
        <button type="button" class={tap} aria-label="Logo: wo ändern?" onclick={() => (hint = hint === 'logo' ? null : 'logo')}></button>
      </div>
      {@render note('logo')}
    </div>
  {:else if page && frame.sender}
    <div role="listitem"><p class="m-0 text-lg font-bold text-[#0054a3]" style:padding="24px {side}px 0">{frame.sender}</p></div>
  {/if}

  <div role="presentation" class="text-base leading-[1.6]" style:padding="{page ? 28 : 32}px {side}px 8px" style:font-family={frame.font}>
    {@render children()}
  </div>

  <div role="listitem">
    <div class="relative text-[13px] leading-[1.6] text-[#5f6670]" style:padding="{page ? 24 : 8}px {side}px {page ? side : 20}px" style:font-family={frame.font} data-testid="frame-foot">
      <div use:words={frame.footer}></div>
      <button type="button" class={tap} aria-label="Kontaktdaten: wo ändern?" onclick={() => (hint = hint === 'foot' ? null : 'foot')}></button>
    </div>
    {@render note('foot')}
  </div>
</div>
