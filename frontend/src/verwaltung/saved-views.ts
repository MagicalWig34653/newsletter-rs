// A recipient filter as a saved view holds it, and how two of them are compared.
export type ViewFilter = Record<string, unknown>;

const LISTS = ['statuses', 'tags_all', 'tags_any', 'tags_none', 'groups', 'sources', 'states', 'tags', 'roles', 'confirmation'];

/** The same filter gives the same text, however its values are ordered or written. */
export function viewKey(filter: ViewFilter): string {
  const entries = Object.entries(filter)
    .map(([key, value]) => {
      if (LISTS.includes(key)) {
        const values = Array.isArray(value) ? value : String(value ?? '').split(',');
        return [key, [...new Set(values.map(String).filter(Boolean))].sort().join(',')];
      }
      return [key, String(value ?? '').trim()];
    })
    .filter(([, value]) => value)
    .sort(([a], [b]) => a.localeCompare(b));
  return JSON.stringify(entries);
}
