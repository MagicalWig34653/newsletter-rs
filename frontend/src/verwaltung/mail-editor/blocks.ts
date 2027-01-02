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
export type Part = 'reason' | 'contact' | 'legal' | 'link_fallback';
export const partLabels: Record<Part, string> = {
  reason: 'Grund der Mail',
  contact: 'Kontakt',
  legal: 'Impressum und Datenschutz',
  link_fallback: 'Hilfe zum Knopf',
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
  /** `whole`: the blocks are the whole mail; the program adds no frame of its own. */
  | { type: 'page'; background?: string; card?: Frame; width?: number; whole?: boolean }
  /** The logo of the confirmation mail; without `media` the one from the settings. */
  | { type: 'logo'; media?: number; width?: number; align?: Align; link?: string }
  /** A small line of the confirmation mail; without `text` what the settings say for its `part`. */
  | { type: 'small'; text?: string; part?: Part }
  /** The signup form: only on the signup page, exactly once; it can be moved, not removed. */
  | { type: 'form'; email_label: string; email_placeholder: string; button_label: string; consent_text: string; consent_hint?: string; choice_title?: string; choice_more?: string; choice_hint?: string }
  /** Buttons, fields and conditional sentences of a state of the reader pages; a part that is not there is absent. */
  | { type: 'controls'; waiting?: string; prompt?: string; email_label?: string; button?: string; alternative?: string; second_button?: string }
  /** The other newsletters somebody still gets: only on the page after unsubscribing; without words the usual ones. */
  | { type: 'others'; title?: string; button?: string; done?: string }
  | { type: 'send_numbers'; sent?: string; skipped?: string; failed?: string }
  | { type: 'unreachable'; title?: string; hint?: string }
);

export type BlockType = Block['type'];

export type Kind = { type: Exclude<BlockType, 'html' | 'form' | 'page'>; label: string; hint: string; part?: Part };

/** Blocks that exist in one mail or page only, offered there while they are missing. */
const ownKinds: Kind[] = [
  { type: 'send_numbers', label: 'Zahlen des Versands', hint: 'Gesendet, übersprungen und nicht erreichbar' },
  { type: 'unreachable', label: 'Nicht erreichbare Adressen', hint: 'Die Liste mit dem Grund; fehlt, wenn alle erreicht wurden' },
  { type: 'others', label: 'Weitere Newsletter', hint: 'Was die Person noch bekommt, mit einem Knopf für alles' },
];

/** Those of `ownKinds` the usual mail or page has. */
export const kindsOf = (usual: Block[] | null | undefined) => ownKinds.filter((k) => usual?.some((b) => b.type === k.type));

/** Offered in addition where the blocks are the whole mail; a line from the settings only while it is missing. */
export function frameKinds(blocks: Block[], page = false): Kind[] {
  const missing = (page ? (['contact', 'legal'] as const) : (['reason', 'contact', 'legal'] as const)).filter((p) => !blocks.some((b) => b.type === 'small' && b.part === p));
  return [
    { type: 'logo', label: 'Logo', hint: 'Das Logo aus den Einstellungen oder ein anderes Bild' },
    { type: 'small', label: 'Kleine Zeile', hint: `Unauffälliger Text, z. B. unten in der ${page ? 'Seite' : 'Mail'}` },
    ...missing.map((part) => ({ type: 'small' as const, part, label: partLabels[part], hint: 'Die Zeile aus den Einstellungen wieder einfügen' })),
  ];
}

/** The footer of a newsletter as the server knows it: what its lines say, and written out for an own HTML mail. */
export type DraftFooter = { lines: Record<'reason' | 'contact' | 'legal', string>; html: string; text: string; unsubscribe_code: string };

/** Codes in a newsletter that the server fills in for each reader, by the names people see. */
export const footerMarks = [
  { code: '{{unsubscribe_link}}', label: 'Abmeldelink' },
  { code: '{{footer_reason}}', label: 'Grund der Mail mit Abmeldelink' },
  { code: '{{footer_contact}}', label: 'Kontakt' },
  { code: '{{footer_legal}}', label: 'Impressum und Datenschutz' },
];

export const isFooterLine = (b: Block) => b.type === 'small' && (b.part === 'reason' || b.part === 'contact' || b.part === 'legal');

/** Where the footer below a newsletter begins: its lines at the very end. */
export function footerStart(blocks: Block[]): number {
  let at = blocks.length;
  while (at > 0 && isFooterLine(blocks[at - 1])) at--;
  return at;
}

/** Whether a newsletter brings its own way to unsubscribe (`mail_blocks::footer`). */
export const hasUnsubscribe = (blocks: Block[]) =>
  blocks.some((b) => b.type === 'small' && b.part === 'reason' && !b.text?.trim()) || JSON.stringify(blocks).includes(footerMarks[0].code);

/** New blocks of a newsletter with the footer it had, or the usual two lines. */
export function withFooter(next: Block[], before: Block[] | null): Block[] {
  if (next.some(isFooterLine) || hasUnsubscribe(next)) return next;
  const kept = before ? before.slice(footerStart(before)) : [];
  return [...next, ...(kept.length ? kept : [newBlock('small', 'reason'), newBlock('small', 'legal')])];
}

/** Whether the blocks are the whole mail, as the server decides it. */
export const isWhole = (blocks: Block[] | null) => !!blocks?.some((b) => (b.type === 'page' && b.whole) || b.type === 'logo' || b.type === 'small');

export const blockName = (b: Block) => (b.type === 'small' && b.part ? partLabels[b.part] : blockLabel(b.type));

export const blockKinds: Kind[] = [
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
  t === 'page' ? 'Aussehen der ganzen Mail' : t === 'html' ? 'HTML-Stück' : t === 'form' ? 'Anmeldeformular' : t === 'controls' ? 'Knöpfe und Felder' : t === 'logo' ? 'Logo' : t === 'small' ? 'Kleine Zeile' : ([...blockKinds, ...ownKinds].find((k) => k.type === t)?.label ?? t);

export function newBlock(type: BlockType, part?: Part): Block {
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
    case 'logo':
      return { type };
    case 'send_numbers':
    case 'unreachable':
    case 'others':
    case 'controls':
      return { type };
    case 'small':
      return part ? { type, part } : { type, text: 'Kleine Zeile' };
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
