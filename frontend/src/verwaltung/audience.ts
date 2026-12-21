// The tags a campaign goes to, in the same words the server uses (src/versand.rs).
export type AudienceTag = { id: number; name: string | null };
export type TagMatch = 'any' | 'all';

export function tagsLabel(tags: AudienceTag[], match: TagMatch | null): string {
  const names = tags.map((t) => `„${t.name ?? 'gelöscht'}“`);
  const last = names.pop() ?? '';
  const list = names.length ? `${names.join(', ')} ${match === 'all' ? 'und' : 'oder'} ${last}` : last;
  return `${tags.length > 1 && match === 'all' ? 'Tags' : 'Tag'} ${list}`;
}

export const withTags = (tags: AudienceTag[], match: TagMatch | null) =>
  `mit ${tags.length > 1 && match === 'all' ? 'den' : 'dem'} ${tagsLabel(tags, match)}`;

/** A tag to choose from, with how many subscribers carry it. */
export type TagChoice = { id: number; name: string; recipients: number; without_proof: number };

/** A reason why people with the tags still get nothing, and how many it applies to. */
export type Excluded = { reason: string; label: string; count: number };
export type AudienceCount = { recipients: number; without_proof: number; excluded: Excluded[] };
