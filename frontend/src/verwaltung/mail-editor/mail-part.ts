/** Puts the mail HTML of a block into the page. The page's security policy blocks `style` attributes, so the
 *  HTML is parsed apart and its styles are set through the style object, which the policy allows. */
export function mailPart(node: HTMLElement, part: string) {
  const put = (h: string) => {
    const doc = new DOMParser().parseFromString(h, 'text/html');
    const styled = [...doc.body.querySelectorAll<HTMLElement>('[style]')].map((el) => {
      const css = el.getAttribute('style') ?? '';
      el.removeAttribute('style');
      return [el, css] as const;
    });
    node.replaceChildren(...doc.body.childNodes);
    for (const [el, css] of styled) el.style.cssText = css;
  };
  put(part);
  return { update: put };
}
