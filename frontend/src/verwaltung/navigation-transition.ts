import { BEREICHE, bereichZu, viewsOf } from './navigation';

export type Slide = 'forward' | 'back';

/** Path inside the administration, without its prefix (`/admin`, or the former one of an installed app). */
function inner(path: string): string {
  const p = path.replace(/^\/(admin|verwaltung)(?=\/|$)/, '');
  return p.replace(/\/+$/, '') || '/';
}

function depth(path: string): number {
  return inner(path).split('/').filter(Boolean).length;
}

/** Which way the new page slides in: deeper (an entry opened) or further down the menu goes forward. */
export function slideDirection(from: string, to: string): Slide {
  const a = bereichZu(inner(from));
  const b = bereichZu(inner(to));
  if (a && b && a.id !== b.id) return BEREICHE.indexOf(b) > BEREICHE.indexOf(a) ? 'forward' : 'back';
  return depth(to) >= depth(from) ? 'forward' : 'back';
}

/**
 * Runs `update` (which swaps the page) and then lets the new content slide in from the side. Only the live page
 * moves: a View Transition lays a picture of the old page over the new one in some browsers and scales it to the new
 * width (card 13A8087A). With reduced motion, or for the same address, the page just changes.
 */
export function withSlide(from: string, to: string, update: () => void | Promise<void>): void {
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (reduced || from === to || staysInPlace(from, to)) {
    void update();
    return;
  }
  const offset = slideDirection(from, to) === 'forward' ? '28px' : '-28px';
  void Promise.resolve(update()).then(() => {
    const page = document.getElementById('inhalt');
    const frame = page?.parentElement;
    if (!page || !frame) return;
    // Only while it moves: the shifted page must not make the window scroll sideways.
    frame.style.overflowX = 'clip';
    const slide = page.animate(
      [{ opacity: 0, transform: `translateX(${offset})` }, { opacity: 1, transform: 'translateX(0)' }],
      { duration: 200, easing: 'ease-out' },
    );
    const done = () => {
      if (!page.getAnimations().length) frame.style.overflowX = '';
    };
    slide.finished.then(done, done);
  });
}

/**
 * Another view of the same page (`viewsOf`): the page stays. The categories of the settings count only on a wide window,
 * where they are a column beside the content.
 */
function staysInPlace(from: string, to: string): boolean {
  const views = viewsOf(inner(from));
  if (!views || views !== viewsOf(inner(to))) return false;
  return views !== 'settings' || window.matchMedia('(min-width: 48rem)').matches;
}
