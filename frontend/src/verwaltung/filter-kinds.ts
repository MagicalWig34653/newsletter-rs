// Shared description of the recipient filters: which URL keys belong to which kind, and how a kind reads as a sentence.
import { capitalized, statusWords } from './status-words';
export type Values = Record<string, string>;
export type Named = { id: number; name: string };

export const tagBuckets = [
  ['tags_all', 'Muss alle haben'],
  ['tags_any', 'Muss mindestens einen haben'],
  ['tags_none', 'Darf keinen haben'],
];
export const kindKeys: Record<string, string[]> = {
  Tags: tagBuckets.map((b) => b[0]),
  Adressgruppe: ['groups'],
  Herkunft: ['sources'],
  Status: ['statuses'],
  Zeitraum: ['signed_up_from', 'signed_up_to'],
  Dazugekommen: ['joined_from'],
  Zustellbarkeit: ['deliverable'],
  Entwurf: ['campaign', 'campaign_part'],
};
export const options: Record<string, string[][]> = {
  statuses: [
    ['subscribed', capitalized(statusWords.subscribed)],
    ['on_list', 'Angemeldet, auch unzustellbar'],
    ['pending', capitalized(statusWords.pending)],
    ['unsubscribed', capitalized(statusWords.unsubscribed)],
    ['cleaned', capitalized(statusWords.cleaned)],
    ['none', capitalized(statusWords.none)],
    ['undeliverable', capitalized(statusWords.undeliverable)],
  ],
  sources: [
    ['form', 'Anmeldeseite'],
    ['staff', 'Verwaltung'],
    ['import', 'Import'],
  ],
  deliverable: [
    ['true', 'Zustellbar'],
    ['false', 'Unzustellbar'],
  ],
};

const ids = (value?: string) => value?.split(',').filter(Boolean) ?? [];
const day = (iso: string) => iso.split('-').reverse().join('.');

/** The filter of one kind as a sentence, e.g. "Tags: A und (B oder C), ohne D". */
export function kindSentence(kind: string, values: Values, tags: Named[], groups: Named[]): string {
  const name = (list: Named[], id: string, gone: string) => list.find((i) => String(i.id) === id)?.name ?? gone;
  const label = (key: string, id: string) => options[key].find((o) => o[0] === id)?.[1].toLowerCase() ?? id;
  if (kind === 'Tags') {
    const tag = (id: string) => name(tags, id, 'gelöschter Tag');
    let required = ids(values.tags_all).map(tag).join(' und ');
    const any = ids(values.tags_any).map(tag);
    if (any.length) {
      if (!required) required = any.join(' oder ');
      else required += any.length > 1 ? ` und (${any.join(' oder ')})` : ` und ${any[0]}`;
    }
    const none = ids(values.tags_none).map(tag);
    if (none.length) required += (required ? ', ' : '') + 'ohne ' + none.join(' und ');
    return 'Tags: ' + required;
  }
  if (kind === 'Adressgruppe') return 'Adressgruppe: ' + ids(values.groups).map((id) => name(groups, id, 'gelöschte Adressgruppe')).join(' oder ');
  if (kind === 'Herkunft') return 'Herkunft: ' + ids(values.sources).map((id) => options.sources.find((o) => o[0] === id)?.[1] ?? id).join(' oder ');
  if (kind === 'Status') return 'Status: ' + ids(values.statuses).map((id) => label('statuses', id)).join(' oder ');
  if (kind === 'Zeitraum') {
    const from = values.signed_up_from ? 'ab ' + day(values.signed_up_from) : '';
    const to = values.signed_up_to ? 'bis ' + day(values.signed_up_to) : '';
    return 'Eingetragen ' + [from, to].filter(Boolean).join(' ');
  }
  if (kind === 'Dazugekommen') return 'Dazugekommen ab ' + day(values.joined_from);
  if (kind === 'Entwurf') return `Entwurf ${values.campaign}: ${values.campaign_part === 'excluded' ? 'nicht dabei' : 'bekommt ihn'}`;
  return 'Zustellbarkeit: ' + label('deliverable', values.deliverable);
}
