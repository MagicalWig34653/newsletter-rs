// Blocks of the mail builder, as the server reads them (`src/mail_blocks.rs`). The server builds the HTML; this
// file only knows the shapes, the names people see and the defaults of a new block.

export type Align = 'left' | 'center' | 'right';
export type SpacerSize = 'small' | 'medium' | 'large';

export const fonts = [
  ['arial', 'Arial'],
  ['helvetica', 'Helvetica'],
  ['verdana', 'Verdana'],
  ['tahoma', 'Tahoma'],
  ['trebuchet', 'Trebuchet'],
  ['georgia', 'Georgia'],
  ['times', 'Times'],
  ['courier', 'Courier'],
] as const;
export type Font = (typeof fonts)[number][0];

export type Border = { width: number; style?: 'solid' | 'dashed' | 'dotted'; color: string; sides?: 'all' | 'left' | 'top' | 'bottom' };
/** A box around blocks; neighbours with the same box share it. */
export type Frame = { background?: string; border?: Border; radius?: number; padding?: [number, number, number, number]; split?: boolean; space?: number };
/** How a block looks; without a value it looks as mails always did. */
export type Look = {
  font?: Font;
  size?: number;
  color?: string;
  link_color?: string;
  line_height?: number;
  bold?: boolean;
  italic?: boolean;
  uppercase?: boolean;
  space?: number;
  frames?: Frame[];
  column?: number;
  column_width?: number;
  gap?: number;
  row_frames?: number;
  split?: boolean;
};
export type ScheduleRow = { time: string; text: string };

export type Block = { look?: Look } & (
  | { type: 'heading'; text: string; align?: Align }
  | { type: 'text'; text: string; align?: Align }
  | { type: 'button'; label: string; url: string; align?: Align; fill?: string; radius?: number; padding?: [number, number] }
  | { type: 'note'; text: string }
  | { type: 'divider' }
  | { type: 'spacer'; size?: SpacerSize }
  | { type: 'image'; media: number; embed?: boolean; link?: string; align?: Align }
  /** An image from "Medien" beside a text; the image on the left unless `image_right`. */
  | { type: 'columns'; media: number; embed?: boolean; text: string; image_right?: boolean }
  /** A part of a pasted mail kept as it was; only converting a mail makes one. */
  | { type: 'html'; html: string }
  | { type: 'schedule'; rows: ScheduleRow[]; time_color?: string; line_color?: string; padding?: [number, number]; time_width?: number }
  /** The look of the whole mail: at most once, at the start. */
  | { type: 'page'; background?: string; card?: Frame; width?: number }
  /** The signup form: only on the signup page, exactly once; it can be moved, not removed. */
  | { type: 'form'; email_label: string; email_placeholder: string; button_label: string; consent_text: string }
);

export type BlockType = Block['type'];

export const blockKinds: { type: Exclude<BlockType, 'html' | 'form' | 'page'>; label: string; hint: string }[] = [
  { type: 'heading', label: 'Überschrift', hint: 'Große Zeile oben oder zwischen Abschnitten' },
  { type: 'text', label: 'Text', hint: 'Absätze mit fett, kursiv, Link und Liste' },
  { type: 'image', label: 'Bild', hint: 'Bild aus „Medien“, über Link oder eingebettet' },
  { type: 'columns', label: 'Zwei Spalten', hint: 'Bild und Text nebeneinander' },
  { type: 'button', label: 'Knopf', hint: 'Auffälliger Link, z. B. „Termin buchen“' },
  { type: 'note', label: 'Hinweis-Kasten', hint: 'Hervorgehobener Absatz mit farbigem Rand' },
  { type: 'schedule', label: 'Zeitplan', hint: 'Uhrzeiten mit dem, was dann ist' },
  { type: 'divider', label: 'Trennlinie', hint: 'Feine Linie zwischen Abschnitten' },
  { type: 'spacer', label: 'Abstand', hint: 'Leerer Raum, klein, mittel oder groß' },
];

export const blockLabel = (t: BlockType) =>
  t === 'page' ? 'Aussehen der ganzen Mail' : t === 'html' ? 'HTML-Stück' : t === 'form' ? 'Anmeldeformular' : (blockKinds.find((k) => k.type === t)?.label ?? t);

export function newBlock(type: BlockType): Block {
  switch (type) {
    case 'heading':
      return { type, text: 'Neue Überschrift', align: 'left' };
    case 'text':
      return { type, text: 'Ihr Text. Ein Klick hier, dann bei den Einstellungen ändern.', align: 'left' };
    case 'button':
      return { type, label: 'Mehr erfahren', url: 'https://', align: 'center' };
    case 'note':
      return { type, text: 'Wichtiger Hinweis' };
    case 'form':
      // Not in the palette: the signup page brings it, and it cannot be removed.
      return { type, email_label: 'Ihre E-Mail-Adresse', email_placeholder: '', button_label: 'Anmelden', consent_text: '' };
    case 'divider':
      return { type };
    case 'spacer':
      return { type, size: 'medium' };
    case 'image':
      return { type, media: 0, embed: false, link: '', align: 'center' };
    case 'columns':
      return { type, media: 0, embed: false, text: 'Text neben dem Bild.', image_right: false };
    case 'html':
      return { type, html: '' };
    case 'schedule':
      return { type, rows: [{ time: '09:00 Uhr', text: 'Begrüßung' }, { time: '10:00 Uhr', text: 'Vortrag' }] };
    case 'page':
      return { type };
  }
}

/** The start of a new mail: what the empty canvas offers with one click. */
export const starter = (): Block[] => [newBlock('heading'), newBlock('text')];

/** Wraps the selection of a text field in a marker (`**`, `*`) or turns it into a link or list. */
export function applyMarkup(
  value: string,
  start: number,
  end: number,
  kind: 'bold' | 'italic' | 'link' | 'list',
): { value: string; start: number; end: number } {
  const before = value.slice(0, start);
  const picked = value.slice(start, end);
  const after = value.slice(end);
  if (kind === 'bold' || kind === 'italic') {
    const m = kind === 'bold' ? '**' : '*';
    const inner = picked || (kind === 'bold' ? 'fett' : 'kursiv');
    return { value: before + m + inner + m + after, start: start + m.length, end: start + m.length + inner.length };
  }
  if (kind === 'link') {
    const label = picked || 'Linktext';
    const url = 'https://';
    const v = `${before}[${label}](${url})${after}`;
    const urlStart = start + label.length + 3;
    return { value: v, start: urlStart, end: urlStart + url.length };
  }
  const lineStart = before.lastIndexOf('\n') + 1;
  const lines = value.slice(lineStart, end || start).split('\n');
  const listed = lines.map((l) => (l.startsWith('- ') ? l : `- ${l}`)).join('\n');
  const v = value.slice(0, lineStart) + listed + value.slice(end || start);
  return { value: v, start: lineStart, end: lineStart + listed.length };
}
