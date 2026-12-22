import { BEREICHE, bereichZu } from './navigation';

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
 * Runs `update` (which swaps the page) inside a View Transition that slides the content sideways.
 * Without browser support, or with reduced motion, `update` just runs. The browser may give up a transition
 * (for example "aborted because of timeout in DOM update"): then `update` still runs once and nothing is thrown.
 */
export function withSlide(from: string, to: string, update: () => void | Promise<void>): void {
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (reduced || from === to || typeof document.startViewTransition !== 'function') {
    void update();
    return;
  }
  let ran = false;
  const once = () => {
    if (ran) return;
    ran = true;
    return update();
  };
  const root = document.documentElement;
  root.dataset.slide = slideDirection(from, to);
  const transition = document.startViewTransition(once);
  // All three promises can reject when the browser aborts the transition; none of that is an error for the person.
  transition.ready.catch(() => {});
  transition.updateCallbackDone.catch(() => {});
  transition.finished.then(
    () => delete root.dataset.slide,
    () => {
      delete root.dataset.slide;
      void once();
    },
  );
}
