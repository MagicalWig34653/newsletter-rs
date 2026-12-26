// Which pictures go on which contact sheet. Pictures keep their own width: phone and tablet pictures of one state
// share a sheet, every desktop width gets its own.
const WIDE = 1024;

/**
 * pictures: [{ browser, width, file, hash }] → [{ name, columns, cell: [w, h], tiles }]. A sheet whose pictures are all
 * byte for byte those of an earlier sheet is left out: there is nothing new to look at.
 */
export function planSheets(pictures) {
  const groups = new Map();
  for (const p of pictures) {
    const movement = p.file.startsWith('movement-');
    const state = movement ? p.file.replace(/--\d+\.jpg$/, '') : p.file.replace(/\.jpg$/, '').replace(/--click-\d+-/, '--click-');
    const full = /--loaded--[a-z]+$/.test(state); // full page pictures are tall: one browser per sheet
    const parts = [state];
    if (movement || full) parts.push(p.browser);
    if (movement || p.width >= WIDE) parts.push(`${p.width}px`);
    const name = parts.join('--');
    if (!groups.has(name)) groups.set(name, { name, movement, full, tiles: [] });
    groups.get(name).tiles.push(p);
  }
  const seen = new Set();
  const sheets = [];
  for (const { name, movement, full, tiles } of groups.values()) {
    tiles.sort((a, b) => a.browser.localeCompare(b.browser) || a.width - b.width || a.file.localeCompare(b.file));
    const wide = tiles[0].width >= WIDE;
    const cell = [Math.max(...tiles.map((t) => t.width)), 2000];
    const columns = movement ? (wide ? 2 : 4) : full ? (wide ? 1 : 2) : wide ? 2 : new Set(tiles.map((t) => t.width)).size;
    const key = tiles.map((t) => t.hash).join();
    if (seen.has(key)) continue;
    seen.add(key);
    sheets.push({ name, columns, cell, tiles });
  }
  return sheets;
}
