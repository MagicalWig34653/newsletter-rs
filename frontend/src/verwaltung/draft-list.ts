// What the draft list filters by; the same fields the assistant gets from the server.
export type Draft = {
  id: number;
  betreff: string;
  status: string;
  angelegt: string;
  editable?: boolean;
  tags_label: string | null;
  recipients: number;
  tested: boolean;
  changed_at: string;
  changed_by: string | null;
};

export type DraftsView = 'tiles' | 'list';
const KEY = 'newsletter.drafts-view';

/** The browser keeps the choice; without storage it lasts as long as the page. */
export function storedView(): DraftsView {
  try {
    return localStorage.getItem(KEY) === 'list' ? 'list' : 'tiles';
  } catch {
    return 'tiles';
  }
}
export function storeView(view: DraftsView) {
  try {
    localStorage.setItem(KEY, view);
  } catch {
    // private window without storage
  }
}

export const testState = (tested: boolean) => (tested ? 'Test-Mail verschickt' : 'Noch nicht getestet');

export function filterDrafts(drafts: Draft[], search: string, values: Record<string, string>): Draft[] {
  const term = search.trim().toLocaleLowerCase('de-DE');
  return drafts.filter(
    (d) =>
      d.betreff.toLocaleLowerCase('de-DE').includes(term) &&
      (!values.tested || String(d.tested) === values.tested) &&
      (!values.changed_by || d.changed_by === values.changed_by),
  );
}
