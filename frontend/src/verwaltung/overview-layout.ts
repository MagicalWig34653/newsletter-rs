/** The own arrangement of the overview (card 09E7441E): tiles in display order, stored per person and newsletter. */

export type Size = 's' | 'm' | 'l';
export type Tile = { id: string; size: Size };
export type CatalogEntry = { id: string; name: string; description: string; sizes: Size[] };
export type Layout = { tiles: Tile[]; customized: boolean; catalog: CatalogEntry[] };

/** Shown while the own arrangement loads; the server sends the same list to everyone who has not changed it. */
export const STANDARD: Tile[] = [
  { id: 'started_draft', size: 'l' },
  { id: 'subscribed', size: 's' },
  { id: 'pending', size: 's' },
  { id: 'unsubscribed', size: 's' },
  { id: 'undeliverable', size: 's' },
  { id: 'subscribers_chart', size: 'm' },
  { id: 'changes_chart', size: 'm' },
  { id: 'last_send', size: 'l' },
  { id: 'sending_today', size: 'l' },
];

export const sizeNames: Record<Size, string> = { s: 'Klein', m: 'Mittel', l: 'Groß' };

/** Columns a tile takes: two on a phone, four on a computer. Two charts of size M stand side by side on a tablet. */
export function span(tile: Tile): string {
  if (tile.size === 's') return 'col-span-1';
  if (tile.size === 'l') return 'col-span-2 lg:col-span-4';
  return tile.id.endsWith('_chart') ? 'col-span-2 sm:col-span-1 lg:col-span-2' : 'col-span-2';
}

/** The list with the tile at `from` moved to `to`. */
export function moved(tiles: Tile[], from: number, to: number): Tile[] {
  if (from < 0 || to < 0 || to >= tiles.length || from === to) return tiles;
  const next = tiles.slice();
  next.splice(to, 0, ...next.splice(from, 1));
  return next;
}
