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

/** Placeholders in the text become named marks; the blocks and the addresses of links keep the codes. */
export function markPlaceholders(root: HTMLElement, list: { code: string; label: string }[]) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const found: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) if (n.textContent?.includes('{{')) found.push(n as Text);
  for (const node of found) {
    const pieces = (node.textContent ?? '').split(/(\{\{[a-z_]+\}\})/).map((piece) => {
      const label = list.find((m) => m.code === piece)?.label;
      if (!label) return piece;
      const mark = document.createElement('span');
      mark.className = 'placeholder-mark';
      // Typed around in „Text ändern“: the name stays whole and stands for its code.
      mark.contentEditable = 'false';
      mark.dataset.code = piece;
      mark.textContent = label;
      return mark;
    });
    node.replaceWith(...pieces);
  }
}

/** `mailPart` for the canvas of a mail with placeholders. */
export function markedMailPart(node: HTMLElement, part: { html: string; marks: { code: string; label: string }[] }) {
  const inner = mailPart(node, part.html);
  markPlaceholders(node, part.marks);
  return {
    update(next: { html: string; marks: { code: string; label: string }[] }) {
      inner.update(next.html);
      markPlaceholders(node, next.marks);
    },
  };
}
