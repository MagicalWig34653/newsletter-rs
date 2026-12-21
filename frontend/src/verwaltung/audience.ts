// The tags a draft goes to, in three buckets like the filter on the page "Empfänger". The sentences come from the
// server (src/versand.rs), so that page, mail and assistant say the same.
export type AudienceTag = { id: number; name: string | null };
export type Bucket = 'all' | 'any' | 'none';
/** The chosen tag ids per bucket. */
export type Picked = Record<Bucket, number[]>;
export const buckets: [Bucket, string][] = [
  ['all', 'Muss alle haben'],
  ['any', 'Muss mindestens einen haben'],
  ['none', 'Darf keinen haben'],
];
export const noTags = (): Picked => ({ all: [], any: [], none: [] });
export const allIds = (p: Picked) => [...p.all, ...p.any, ...p.none];
export const wantedIds = (p: Picked) => [...p.all, ...p.any];
/** The same choice gives the same text, whatever the order. */
export const pickedKey = (p: Picked) => buckets.map(([b]) => [...p[b]].sort((x, y) => x - y).join(',')).join('|');
export const fromServer = (b: Record<Bucket, AudienceTag[]>): Picked => ({ all: b.all.map((t) => t.id), any: b.any.map((t) => t.id), none: b.none.map((t) => t.id) });

/** A tag to choose from, with how many subscribers carry it. */
export type TagChoice = { id: number; name: string; recipients: number; without_proof: number };

/** A reason why people with the tags still get nothing, and how many it applies to. */
export type Excluded = { reason: string; label: string; count: number };
export type AudienceCount = { recipients: number; without_proof: number; excluded: Excluded[]; sentence: string };
