import { BEREICHE, bereichZu } from './navigation';

export type Slide = 'forward' | 'back';

const BASE = '/verwaltung';

/** Path inside the administration, without the `/verwaltung` prefix. */
function inner(path: string): string {
  const p = path.startsWith(BASE) ? path.slice(BASE.length) : path;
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
 * Runs `update` (which swaps the page) inside a View Transition that slides the content sideways.
 * Without browser support, or with reduced motion, `update` just runs.
 */
export function withSlide(from: string, to: string, update: () => void | Promise<void>): void {
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (reduced || from === to || typeof document.startViewTransition !== 'function') {
    void update();
    return;
  }
  const root = document.documentElement;
  root.dataset.slide = slideDirection(from, to);
  const transition = document.startViewTransition(update);
  const done = () => delete root.dataset.slide;
  // An aborted transition (for example a slow page swap in a background tab) must never surface as an error.
  transition.ready.catch(() => {});
  transition.updateCallbackDone.catch(() => {});
  transition.finished.then(done, done);
}
