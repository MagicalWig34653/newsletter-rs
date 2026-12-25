// Statistics "Einfach" or "Einfach und ausführlich" (card 52DE217A). The level of a person is set on their page and
// enforced on the server; whoever has both picks here, and the choice holds on every statistics page.
import { app } from './api.svelte';

export type View = 'simple' | 'detailed';
const KEY = 'nl-statistics-view';

function stored(): View {
  try {
    return localStorage.getItem(KEY) === 'simple' ? 'simple' : 'detailed';
  } catch {
    return 'detailed';
  }
}

const choice = $state({ view: stored() });

export const statistics = {
  get mayDetail() {
    return app.sitzung?.benutzer.statistics_level === 'detailed';
  },
  get view(): View {
    return this.mayDetail ? choice.view : 'simple';
  },
  get simple() {
    return this.view === 'simple';
  },
  set(view: View) {
    choice.view = view;
    try {
      localStorage.setItem(KEY, view);
    } catch {
      // Private window: the choice holds until the page is closed.
    }
  },
};

/** 1.242 */
export const count = (n: number) => n.toLocaleString('de-DE');
