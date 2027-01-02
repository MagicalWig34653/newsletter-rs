// Shared types and helpers of the page „Medien“ (list and one medium). A medium is an image or a PDF.

export type MediaUse = { id: number; subject: string; sent: boolean; status: string; finished_at: string | null };

export type Medium = {
  id: number;
  filename: string;
  mime: string;
  bytes: number;
  width: number;
  height: number;
  original_bytes: number;
  /** What the upload started from; null for older media and a restored version. */
  original: { bytes: number; width: number; height: number; format: string } | null;
  first_frame_only: boolean;
  alt_text: string;
  created_at: string;
  link: string;
  /** What goes into a draft; sending replaces it with the customer's address. */
  url: string;
  preview: string;
  previous: { bytes: number; width: number; height: number; replaced_at: string; expires_at: string } | null;
};

/** Storage of the newsletter, previous versions included. */
export type StorageUse = { used_bytes: number; storage_limit_bytes: number };
export const isStorageFull = (s: StorageUse) => s.used_bytes >= s.storage_limit_bytes;

/** What helps when the storage is full, also when every file is in use: delete, or a higher limit and who sets it. */
export function fullStorageText(canEdit: boolean, operator: boolean, where = '') {
  if (!canEdit) return 'Der Speicher ist voll. Platz schafft, wer Medien ändern darf; mehr Speicher gibt, wer alle Newsletter verwaltet.';
  const more = operator ? 'Den geben Sie unter „Newsletter“ → „Bearbeiten“.' : 'Den gibt, wer alle Newsletter verwaltet.';
  return `Der Speicher ist voll. Löschen Sie ${where}Bilder oder PDFs, die „Noch nicht verwendet“ sind. Gibt es keine, hilft nur mehr Speicher: ${more}`;
}

/** What the newsletter's appearance uses an image for. */
export type AppearanceUses = { logo?: boolean; symbol?: boolean; link_preview?: boolean };

export type ListedMedium = Medium & AppearanceUses & { uses: number; fetches_total: number };

export type MediumDetail = Medium & AppearanceUses & {
  used_in: MediaUse[];
  hidden: number;
  in_sent: boolean;
  own_address: boolean;
  can_edit: boolean;
  /** Part of a newsletter the person may not edit: the file stays as it is for them. */
  locked: boolean;
  fetches: Fetches;
};

/** Fetches of a link: all in all and the last 30 days, oldest first. Nothing says who fetched. */
export type Fetches = { total: number; last_at: string | null; per_day: { day: string; count: number }[] };

export const isPdf = (m: { mime: string }) => m.mime === 'application/pdf';
/** What a person calls the medium. */
export const noun = (m: { mime: string }) => (isPdf(m) ? 'PDF' : 'Bild');

export const MAX_UPLOAD = 15 * 1024 * 1024;
export const MAX_DESCRIPTION = 300;

export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} Byte`;
  if (bytes < 1_000_000) return `${Math.ceil(bytes / 1000).toLocaleString('de-DE')} KB`;
  return `${(bytes / 1_000_000).toLocaleString('de-DE', { maximumFractionDigits: 1 })} MB`;
}

const FORMATS: Record<string, string> = { 'image/jpeg': 'JPEG', 'image/png': 'PNG', 'image/gif': 'GIF' };

/** Before and after of an upload (concept view M.3): the main line and the notes below it. */
export function reduction(m: Medium): { line: string; notes: string[] } {
  if (isPdf(m)) return { line: `${size(m.bytes)} · PDF`, notes: ['Unverändert übernommen.'] };
  const format = FORMATS[m.mime] ?? m.mime;
  const o = m.original;
  const after = `${size(m.bytes)} · ${format}, ${m.width} px breit`;
  if (!o) return { line: after, notes: [] };
  const notes: string[] = [];
  if (o.format !== format && !m.first_frame_only) notes.push(`Umgewandelt von ${o.format} in ${format}.`);
  if (m.mime === 'image/png') notes.push('Transparenz bleibt erhalten.');
  if (o.width !== m.width) notes.push(`Verkleinert von ${o.width} × ${o.height} auf ${m.width} × ${m.height} Pixel.`);
  if (!notes.length && !m.first_frame_only) notes.push('Unverändert übernommen.');
  return { line: `${size(o.bytes)} → ${after}`, notes };
}

export const newsletters = (n: number) => `${n.toLocaleString('de-DE')} ${n === 1 ? 'Newsletter' : 'Newslettern'}`;

/** What the list says an image is used for. */
export function usedFor(m: ListedMedium) {
  const uses = [
    m.logo && 'Logo',
    m.symbol && 'Symbol',
    m.link_preview && 'Vorschaubild für Links',
    m.uses > 0 && `In ${newsletters(m.uses)}`,
  ].filter(Boolean);
  return uses.join(' · ') || 'Noch nicht verwendet';
}

/** The file as base64, or the message why it cannot be sent. */
export async function encodeFile(file: File): Promise<{ data: string } | { error: string }> {
  if (file.size > MAX_UPLOAD) return { error: 'Die Datei ist größer als 15 MB. Bitte kleiner speichern und noch einmal wählen.' };
  return new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => resolve({ data: String(reader.result).split(',', 2)[1] ?? '' });
    reader.onerror = () => resolve({ error: 'Die Datei ließ sich nicht lesen. Bitte noch einmal wählen.' });
    reader.readAsDataURL(file);
  });
}
