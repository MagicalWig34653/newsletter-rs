// The marker of a `.segmented` switch: one surface under the chosen entry that glides from the old one to the new one.
// The entries say which one is chosen with `aria-pressed="true"` (buttons) or `aria-current="page"` (links).

export function segmented(node: HTMLElement) {
  let frame = 0;
  const place = () => {
    const chosen = node.querySelector<HTMLElement>(':scope > [aria-pressed="true"], :scope > [aria-current="page"]');
    // Without a size (hidden) there is nothing to measure; the chosen entry keeps its own background then.
    node.classList.toggle('has-marker', !!chosen?.offsetWidth);
    if (!chosen?.offsetWidth) return;
    node.style.setProperty('--marker-x', `${chosen.offsetLeft}px`);
    node.style.setProperty('--marker-y', `${chosen.offsetTop}px`);
    node.style.setProperty('--marker-width', `${chosen.offsetWidth}px`);
    node.style.setProperty('--marker-height', `${chosen.offsetHeight}px`);
    // It glides only from the second position on, never in from the corner.
    frame ||= requestAnimationFrame(() => node.classList.add('marker-glides'));
  };
  const choice = new MutationObserver(place);
  choice.observe(node, { subtree: true, childList: true, attributeFilter: ['aria-pressed', 'aria-current'] });
  const size = new ResizeObserver(place);
  for (const element of [node, ...node.children]) size.observe(element);
  place();
  return {
    destroy() {
      choice.disconnect();
      size.disconnect();
      cancelAnimationFrame(frame);
    },
  };
}
