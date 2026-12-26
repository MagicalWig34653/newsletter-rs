// Pictures in the middle of a movement. Every View Transition and CSS animation is paused at its start and then set
// to 0, 50, 100 … ms, so each engine gives the same frames however fast the machine is.
export const FRAME_STEP = 50;

/** Installed before any page script: notes every View Transition and, when asked, holds its animations. */
export function holdTransitions() {
  window.__transitions = 0;
  window.__hold = false;
  const start = document.startViewTransition?.bind(document);
  if (!start) return;
  document.startViewTransition = (update) => {
    window.__transitions++;
    const transition = start(update);
    if (window.__hold) transition.ready.then(() => document.getAnimations().forEach((a) => a.pause()), () => {});
    return transition;
  };
}

/** What one paused frame looks like to the program: who is on screen twice, what gets stretched. */
function inspectFrame() {
  const found = [];
  const root = document.documentElement;
  const names = new Set(['root']);
  for (const el of document.querySelectorAll('*')) {
    const name = getComputedStyle(el).viewTransitionName;
    if (name && name !== 'none') names.add(name);
  }
  for (const a of document.getAnimations()) {
    const pseudo = a.effect?.pseudoElement ?? '';
    const m = pseudo.match(/^::view-transition-(group|old|new)\((.+?)\)/);
    if (m) names.add(m[2]);
  }
  const shown = (pseudo) => {
    const s = getComputedStyle(root, pseudo);
    return s.display !== 'none' && s.visibility !== 'hidden' && Number(s.opacity) > 0.08 && parseFloat(s.width) > 1;
  };
  if (document.getAnimations().some((a) => (a.effect?.pseudoElement ?? '').startsWith('::view-transition'))) {
    for (const name of names) {
      if (shown(`::view-transition-old(${name})`) && shown(`::view-transition-new(${name})`)) {
        found.push({ rule: 'pages-overlap', what: `old and new picture of "${name}" are drawn over each other` });
      }
    }
  }
  // The picture of the new page is painted above the whole document, also above a menu or dialog still open there.
  for (const name of names) {
    if (name === 'root' || !shown(`::view-transition-new(${name})`)) continue;
    const page = [...document.querySelectorAll('*')].find((e) => getComputedStyle(e).viewTransitionName === name);
    if (!page) continue;
    const p = page.getBoundingClientRect();
    const above = [...document.querySelectorAll('body *')].find((e) => {
      const s = getComputedStyle(e);
      if (s.position !== 'fixed' || s.visibility === 'hidden' || Number(s.opacity) <= 0.08 || e.contains(page) || page.contains(e)) return false;
      if (s.viewTransitionName && s.viewTransitionName !== 'none') return false;
      const r = e.getBoundingClientRect();
      return Math.min(r.right, p.right, innerWidth) - Math.max(r.left, p.left, 0) > 40
        && Math.min(r.bottom, p.bottom, innerHeight) - Math.max(r.top, p.top, 0) > 40;
    });
    if (above) found.push({ rule: 'pages-overlap', what: `the new picture of "${name}" is drawn above an open menu or dialog` });
  }
  for (const a of document.getAnimations()) {
    const pseudo = a.effect?.pseudoElement ?? '';
    const frames = a.effect?.getKeyframes?.() ?? [];
    if (!pseudo.startsWith('::view-transition-group') || frames.length < 2) continue;
    for (const side of ['width', 'height']) {
      const [from, to] = [parseFloat(frames[0][side]), parseFloat(frames.at(-1)[side])];
      if (from && to && Math.abs(from - to) / to > 0.05) found.push({ rule: 'stretched-transition', what: `${pseudo} changes its ${side} from ${Math.round(from)} to ${Math.round(to)}px while the old picture is scaled` });
    }
  }
  // Two pages in the DOM at once (cross-fades done by the app itself).
  const heads = [...document.querySelectorAll('main h1')].filter((h) => !h.closest('[contenteditable]') && h.getBoundingClientRect().width > 0 && Number(getComputedStyle(h).opacity) > 0.08);
  if (heads.length > 1) found.push({ rule: 'pages-overlap', what: `two page titles at once: ${heads.map((h) => h.textContent.trim()).join(' / ')}` });
  return found;
}

/**
 * Runs `act` (a click) and photographs the movement. Returns { findings, frames, transitions, longFrames }.
 * `shoot(index)` stores one picture and returns its file name.
 */
export async function filmMovement(page, act, shoot) {
  const before = await page.evaluate(() => { window.__hold = true; return window.__transitions; });
  await act();
  await page.waitForTimeout(120);
  const findings = new Map();
  const frames = [];
  const length = await page.evaluate(() => Math.max(0, ...document.getAnimations()
    .filter((a) => a.effect?.getTiming().iterations !== Infinity)
    .map((a) => { a.pause(); return Number(a.effect.getComputedTiming().endTime) || 0; })));
  for (let t = 0, i = 0; length && t < Math.min(length, 600); t += FRAME_STEP, i++) {
    await page.evaluate((at) => document.getAnimations().forEach((a) => { if (a.effect?.getTiming().iterations !== Infinity) a.currentTime = at; }), t);
    const file = await shoot(i);
    frames.push(file);
    for (const f of await page.evaluate(inspectFrame)) if (!findings.has(f.what)) findings.set(f.what, { ...f, image: file });
  }
  const transitions = await page.evaluate((n) => {
    window.__hold = false;
    document.getAnimations().forEach((a) => { if (a.effect?.getTiming().iterations !== Infinity) a.finish(); });
    return window.__transitions - n;
  }, before);
  return { findings: [...findings.values()], frames, transitions };
}

/** The longest gap between two painted frames while `act` moves the page, unpaused. */
export async function longestFrame(page, act) {
  await page.evaluate(() => {
    window.__gap = 0;
    let last = performance.now();
    const end = last + 900;
    const tick = (now) => { window.__gap = Math.max(window.__gap, now - last); last = now; if (now < end) requestAnimationFrame(tick); };
    requestAnimationFrame(tick);
  });
  await act();
  await page.waitForTimeout(950);
  return page.evaluate(() => Math.round(window.__gap));
}
