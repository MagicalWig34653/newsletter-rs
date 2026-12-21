// Shared types and helpers of the page „Medien“ (list and one medium).

export type MediaUse = { id: number; subject: string; sent: boolean; status: string; finished_at: string | null };

export type Medium = {
  id: number;
  filename: string;
  mime: string;
  bytes: number;
  width: number;
  height: number;
  original_bytes: number;
  first_frame_only: boolean;
  alt_text: string;
  created_at: string;
  link: string;
  preview: string;
  previous: { bytes: number; width: number; height: number; replaced_at: string; expires_at: string } | null;
};

export type ListedMedium = Medium & { uses: number; fetches_total: number };

export type MediumDetail = Medium & {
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

export const MAX_UPLOAD = 15 * 1024 * 1024;
export const MAX_DESCRIPTION = 300;

export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} Byte`;
  if (bytes < 1_000_000) return `${Math.ceil(bytes / 1000).toLocaleString('de-DE')} KB`;
  return `${(bytes / 1_000_000).toLocaleString('de-DE', { maximumFractionDigits: 1 })} MB`;
}

export const newsletters = (n: number) => `${n.toLocaleString('de-DE')} ${n === 1 ? 'Newsletter' : 'Newslettern'}`;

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
