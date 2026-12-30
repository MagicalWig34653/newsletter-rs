// What the click-through measures on every state. `measure` runs inside the page (page.evaluate), so it must not
// use anything from outside its own body. It returns [{ rule, what, text, rect }]. A finding is a candidate:
// the reviewing agent decides, the rules only make sure nothing obvious is skipped.
export function measure({ mail = false } = {}) {
  const out = [];
  const add = (rule, el, what, text) => {
    const r = el.getBoundingClientRect();
    out.push({
      rule, what,
      text: String(text ?? el.textContent ?? '').replace(/\s+/g, ' ').trim().slice(0, 90),
      el: `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ''}${typeof el.className === 'string' && el.className ? `.${el.className.trim().split(/\s+/).slice(0, 3).join('.')}` : ''}`,
      rect: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)],
    });
  };
  const all = [...document.body.querySelectorAll('*')];
  // Screen-reader-only text (1px boxes, clipped) is not on screen.
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return false;
    for (let e = el; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.display === 'none' || s.visibility === 'hidden' || Number(s.opacity) < 0.05 || s.clip === 'rect(0px, 0px, 0px, 0px)' || s.clipPath === 'inset(50%)') return false;
    }
    return true;
  };
  // An open modal hides the page behind it on purpose.
  const modal = document.querySelector('dialog[open], [role="dialog"], [role="alertdialog"]');
  const inScope = (el) => !modal || modal.contains(el);
  const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const rgba = (color) => {
    ctx.clearRect(0, 0, 1, 1);
    ctx.fillStyle = 'rgba(0,0,0,0)';
    ctx.fillStyle = color;
    ctx.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = ctx.getImageData(0, 0, 1, 1).data;
    return [r, g, b, a / 255];
  };
  const over = ([r, g, b, a], [R, G, B]) => [r * a + R * (1 - a), g * a + G * (1 - a), b * a + B * (1 - a), 1];
  /** Colour seen behind `el` (own fill included); null when an image or gradient is in the way. */
  const backdrop = (el) => {
    const layers = [];
    for (let e = el; e; e = e.parentElement) {
      const s = getComputedStyle(e);
      if (s.backgroundImage !== 'none') return null;
      const c = rgba(s.backgroundColor);
      if (c[3] > 0) layers.push(c);
      if (c[3] >= 0.999) break;
    }
    // A mail declares its colour schemes in its head instead of in CSS.
    const schemes = `${getComputedStyle(document.documentElement).colorScheme} ${document.querySelector('meta[name="color-scheme"]')?.content ?? ''}`;
    const base = matchMedia('(prefers-color-scheme: dark)').matches && schemes.includes('dark') ? [18, 18, 18] : [255, 255, 255];
    return layers.reverse().reduce((under, top) => over(top, under), [...base, 1]);
  };
  const lum = ([r, g, b]) => {
    const [R, G, B] = [r, g, b].map((v) => { const x = v / 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; });
    return 0.2126 * R + 0.7152 * G + 0.0722 * B;
  };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
  const hsl = ([r, g, b]) => {
    const [R, G, B] = [r / 255, g / 255, b / 255];
    const max = Math.max(R, G, B), min = Math.min(R, G, B), d = max - min, l = (max + min) / 2;
    if (!d) return [0, 0, l];
    const h = max === R ? ((G - B) / d + 6) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
    return [h * 60, d / (1 - Math.abs(2 * l - 1)), l];
  };
  const isRed = (c) => { const [h, s] = hsl(c); return (h < 20 || h > 340) && s > 0.4; };
  const isGreen = (c) => { const [h, s] = hsl(c); return h > 80 && h < 175 && s > 0.2; };
  const isOrange = (c) => { const [h, s, l] = hsl(c); return h >= 14 && h <= 40 && s > 0.6 && l > 0.25 && l < 0.7; };
  const ownText = (el) => [...el.childNodes].filter((n) => n.nodeType === 3 && n.textContent.trim()).map((n) => n.textContent).join('').trim();
  const disabled = (el) => !!el.closest('[disabled], [aria-disabled="true"], fieldset:disabled');

  if (document.documentElement.scrollWidth > innerWidth + 1) {
    add('sideways-scroll', document.body, `page is ${document.documentElement.scrollWidth}px wide in a ${innerWidth}px window`, '');
  }

  for (const el of all) {
    if (el.closest('svg') && el.tagName !== 'svg') continue;
    if (!inScope(el) || !visible(el)) continue;
    const s = getComputedStyle(el);
    const r = el.getBoundingClientRect();

    // Columns that are only reached by scrolling a list sideways are cut off at first sight.
    if (/auto|scroll/.test(s.overflowX) && el !== document.body && el.scrollWidth > el.clientWidth + 8 && el.querySelector('table, [role="row"], li, input[type="checkbox"]')) {
      add('cut-off-sideways', el, `the list is ${el.scrollWidth}px wide in a ${el.clientWidth}px box`);
    }

    if (el.matches('li, tr') && r.width > 0) {
      const buttons = [...el.querySelectorAll('button')].filter(visible);
      const stacked = buttons.some((a, i) => buttons.slice(i + 1).some((b) => {
        const x = a.getBoundingClientRect(), y = b.getBoundingClientRect();
        return a.parentElement === b.parentElement && y.top >= x.bottom - 1 && r.width > x.width + y.width + 100;
      }));
      if (stacked) add('stacked-row-buttons', el, 'the buttons of a row stand on top of each other although there is room');
    }

    if (el.matches('button, a[href], [role="button"]') && !disabled(el)) {
      const label = el.textContent.trim();
      // What cannot be undone is asked for in red.
      if (/endgültig (löschen|entfernen)/i.test(label) || (/^(löschen|entfernen)$/i.test(label) && el.closest('dialog, [role="dialog"], [role="alertdialog"]'))) {
        const seen = backdrop(el);
        const colours = [seen, over(rgba(s.color), seen ?? [255, 255, 255])];
        if (parseFloat(s.borderTopWidth) > 0) colours.push(over(rgba(s.borderTopColor), seen ?? [255, 255, 255]));
        if (!colours.some((c) => c && isRed(c))) add('destructive-not-red', el, 'a button that deletes for good is not red');
      }
      const bar = el.closest('[role="toolbar"]')?.getBoundingClientRect();
      if (bar && (r.top < bar.top - 4 || r.bottom > bar.bottom + 4)) add('outside-bar', el, 'a button sticks out of its toolbar');
    }

    if (s.textOverflow === 'ellipsis' && el.scrollWidth > el.clientWidth + 1 && el.textContent.trim()) {
      add('truncated', el, `text is cut to "…" (${el.clientWidth}px of ${el.scrollWidth}px)`);
    }

    const text = ownText(el);
    if (text && !mail) {
      const range = document.createRange();
      range.selectNodeContents(el);
      const boxes = [...range.getClientRects()].filter((x) => x.width > 0.5 && x.right > 0 && x.left < innerWidth);
      let scrolls = false;
      for (let e = el; e && e !== document.body; e = e.parentElement) if (getComputedStyle(e).overflowX !== 'visible') scrolls = true;
      if (!scrolls && boxes.some((x) => x.left < 4 || x.right > innerWidth - 4)) add('text-at-edge', el, 'text touches the edge of the window');
      // "12 %" or "1.234" broken apart is read as two numbers.
      if (text.length <= 16 && /^[+\-−]?\d[\d.,]*( ?[%€]| \p{L}+)?$/u.test(text) && new Set(boxes.map((x) => Math.round(x.top))).size > 1) add('wrapped-number', el, 'a number is wrapped');
    }
    if (text && !disabled(el)) {
      for (const node of el.childNodes) {
        if (node.nodeType !== 3) continue;
        // A word broken across two lines, although the line could break at a space, slash or hyphen instead.
        for (const m of node.textContent.matchAll(/[^\s/\-–.@_?&=:]{3,}/g)) {
          if (/[\[\]()<>]/.test(m[0])) continue;
          // A long link in a mail has no place to break, so it breaks anywhere.
          if (mail && [...node.textContent.matchAll(/\S+:\/\/\S+/g)].some((u) => m.index >= u.index && m.index < u.index + u[0].length)) continue;
          const range = document.createRange();
          range.setStart(node, m.index);
          range.setEnd(node, m.index + m[0].length);
          const tops = new Set([...range.getClientRects()].filter((x) => x.width > 0.5).map((x) => Math.round(x.top)));
          if (tops.size > 1 && s.hyphens !== 'auto') { add('mid-word-break', el, `the word "${m[0].slice(0, 30)}" is split across lines`); break; }
        }
      }
      const bg = backdrop(el);
      if (bg) {
        const fg = over(rgba(s.color), bg);
        const size = parseFloat(s.fontSize);
        const need = size >= 24 || (size >= 18.5 && Number(s.fontWeight) >= 700) ? 3 : 4.5;
        const got = ratio(fg, bg);
        if (got < need - 0.05 && rgba(s.color)[3] > 0.3) add('low-contrast', el, `contrast ${got.toFixed(2)} (needs ${need})`);
      }
      if (/noch nicht übernommen|fehlgeschlagen|nicht zugestellt|Achtung|ist abgelaufen|nicht erreichbar/i.test(text) && bg && !isRed(over(rgba(s.color), bg)) && !isRed(bg)) {
        add('critical-not-red', el, 'a critical notice without red');
      }
    }

    const fill = rgba(s.backgroundColor);
    if (fill[3] > 0.05) {
      const seen = backdrop(el);
      if (seen && isGreen(seen) && r.width * r.height > 600 && !disabled(el)) add('green-surface', el, `green area ${Math.round(r.width)}×${Math.round(r.height)}`);
      if (seen && isOrange(seen) && el.matches('button, a, [role="button"]') && el.textContent.trim() && !disabled(el)) {
        const label = [...el.querySelectorAll('*'), el].find((x) => ownText(x));
        const color = label && over(rgba(getComputedStyle(label).color), seen);
        if (color && lum(color) < 0.8) add('orange-button-dark-text', el, `orange button without white text (contrast ${ratio(color, seen).toFixed(2)})`);
      }
    }

    // A filled, square, shadowless bar with controls on a surface of another tone: it reads as a stray rectangle.
    const parent = el.parentElement;
    if (parent && fill[3] > 0.5 && !el.matches('button, a, input, select, textarea, main, nav, aside, header, footer, body, table, thead, tr, th, td, li')
      && r.height >= 30 && r.height <= 200 && r.width >= 250 && r.width < innerWidth - 40
      && parseFloat(s.borderTopLeftRadius) === 0 && parseFloat(s.borderBottomRightRadius) === 0
      // A CSS reset leaves "solid 0px" everywhere, so the width decides, not the style.
      && parseFloat(s.borderTopWidth) === 0 && parseFloat(s.borderLeftWidth) === 0 && s.boxShadow === 'none'
      && el.querySelector('button, [role="tab"], [role="toolbar"]')) {
      const behind = backdrop(parent);
      if (behind && ratio(over(fill, behind), behind) > 1.015) add('square-bar', el, 'square filled rectangle behind a bar');
    }

    // A small icon tile inside a filled strip sits closer to one edge than to the other.
    if (parent && fill[3] > 0.5 && r.width >= 24 && r.width <= 64 && Math.abs(r.width - r.height) < 6
      && el.querySelector(':scope > svg, :scope > img') && !el.matches('input')) {
      const strip = [parent, parent.parentElement].find((x) => x && rgba(getComputedStyle(x).backgroundColor)[3] > 0.03 && x.getBoundingClientRect().width > r.width * 2.5);
      if (strip) {
        const p = strip.getBoundingClientRect();
        const left = r.left - p.left, top = r.top - p.top, bottom = p.bottom - r.bottom;
        // Only a tile at the start of the strip; a button at its far end is meant to be there.
        if (p.height <= 90 && left >= 0 && left <= 40 && Math.abs(left - Math.min(top, bottom)) > 4) add('uneven-tile-inset', el, `inset left ${Math.round(left)}px, top ${Math.round(top)}px`, strip.textContent);
      }
    }

    if (el.matches('svg.lucide-check, svg.lucide-circle-check') && el.closest('li, ol, [data-step]') && !el.closest('button, [role="checkbox"]')) {
      const [h, sat] = hsl(rgba(s.color));
      if (!(h > 80 && h < 175 && sat > 0.2)) add('passed-step-not-green', el, 'the tick of a passed step is not green', el.closest('li, [data-step]')?.textContent);
    }

    if (el.matches('button, a[href], input:not([type="hidden"]), select, textarea, [role="tab"], [role="menuitem"], [role="switch"]') && !disabled(el)) {
      const x = r.x + r.width / 2, y = r.y + r.height / 2;
      // Scrolled out of its own box is not covered.
      let inView = x >= 0 && y >= 0 && x < innerWidth && y < innerHeight;
      for (let e = el.parentElement; e && inView; e = e.parentElement) {
        const o = getComputedStyle(e);
        if (o.overflowY === 'visible' && o.overflowX === 'visible') continue;
        const box = e.getBoundingClientRect();
        if (e !== document.body && e !== document.documentElement) inView = x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
      }
      if (inView) {
        const top = document.elementFromPoint(x, y);
        // Custom checkboxes lie invisibly under their label; sticky bars cover what scrolls beneath them.
        const label = el.closest('label') ?? (el.id ? document.querySelector(`label[for="${CSS.escape(el.id)}"]`) : null);
        const scroller = (e) => { for (; e; e = e.parentElement) if (['fixed', 'sticky'].includes(getComputedStyle(e).position)) return true; return false; };
        // A fixed panel under another fixed one never scrolls free (a sheet under the sidebar). An open dialog, its
        // backdrop and the menu drawer (the rest is inert then) are meant to lie on top.
        const layer = (e) => { for (; e; e = e.parentElement) if (getComputedStyle(e).position === 'fixed') return e; return null; };
        const mine = layer(el), cover = layer(top);
        const modal = [...document.querySelectorAll('[role="dialog"], [role="alertdialog"], dialog[open]')].some((d) => d.getBoundingClientRect().height > 1 && !d.contains(el));
        const stuck = mine && cover && !cover.contains(mine) && !mine.contains(cover) && !modal && !el.closest('[inert]')
          && cover.getBoundingClientRect().width < innerWidth * 0.95;
        if (top && top !== el && !el.contains(top) && !top.contains(el) && !label?.contains(top) && (stuck || !scroller(top))) {
          add('covered-control', el, `covered by <${top.tagName.toLowerCase()}> "${top.textContent.trim().slice(0, 30)}"`, el.textContent || el.getAttribute('aria-label'));
        }
      }
    }
  }
  return out;
}

/**
 * Does the card of the draft `subject` show its mail, that is the text `marker`? The preview is a sandboxed frame, so
 * the page itself cannot read it; the browser driver can. Null when there is no such card.
 */
export async function draftCardShowsMail(page, marker, subject) {
  const found = await page.evaluate(([mark, title]) => {
    const main = document.querySelector('main');
    let card = [...main.querySelectorAll('*')].find((e) => !e.children.length && e.textContent.includes(title));
    while (card?.parentElement && card.parentElement !== main && !card.querySelector('input, [role="checkbox"]')) card = card.parentElement;
    if (!card) return null;
    card.setAttribute('data-ui-check-card', '');
    return card.textContent.includes(mark) || !!card.querySelector('img[src*="preview"]');
  }, [marker, subject]);
  if (found !== false) return found;
  for (const frame of await page.locator('[data-ui-check-card] iframe').elementHandles()) {
    await frame.scrollIntoViewIfNeeded(); // loading="lazy"
    const content = await frame.contentFrame();
    if (await content?.getByText(marker).first().waitFor({ state: 'attached', timeout: 5000 }).then(() => true, () => false)) return true;
  }
  return false;
}

/**
 * Switches the colour scheme and brings the page to the end of it, so that neither picture nor measurement shows a state
 * half way: waits for the administration to follow (it switches by script, a browser without a screen may tell it only
 * with a later frame) with colour transitions turned off. False when the administration did not follow.
 */
export async function switchScheme(page, scheme) {
  // A constructed style sheet passes the CSP. It is on before the switch, so that no colour transition can start, and
  // it ends those a click left running.
  await page.evaluate(() => {
    window.__still ??= new CSSStyleSheet();
    window.__still.replaceSync('*, *::before, *::after { transition: none !important; }');
    document.adoptedStyleSheets = [...document.adoptedStyleSheets.filter((s) => s !== window.__still), window.__still];
  });
  await page.emulateMedia({ colorScheme: scheme });
  await page.evaluate(() => new Promise((done) => { requestAnimationFrame(() => requestAnimationFrame(done)); setTimeout(done, 500); }));
  const followed = await page.waitForFunction((dark) => {
    if (!location.pathname.startsWith('/admin')) return true;
    let chosen = null;
    try { chosen = localStorage.getItem('nl-darstellung'); } catch { /* no storage */ }
    // Somebody who chose light or dark keeps it, whatever the system says.
    return chosen === 'hell' || chosen === 'dunkel' || document.documentElement.classList.contains('dark') === dark;
  }, scheme === 'dark', { timeout: 5000, polling: 100 }).then(() => true, () => false);
  await page.waitForTimeout(120);
  await page.evaluate(() => {
    void document.body.offsetHeight; // the styles are worked out before transitions are allowed again
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== window.__still);
  });
  return followed;
}
