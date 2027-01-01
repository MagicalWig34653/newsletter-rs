// Administration status symbols. The shapes differ, so the status is readable without colour.
import { ArrowUp, Ban, CircleCheck, CircleHelp, CircleMinus, CircleX, Clock, MailX, Tag, TriangleAlert, Users } from '@lucide/svelte';
import { statusWords } from './status-words';

export const statusColors = {
  success: 'text-(--status-subscribed)',
  warning: 'text-(--status-pending)',
  error: 'text-(--status-undeliverable)',
  neutral: 'text-(--status-inactive)',
};
type Mark = { icon: typeof CircleCheck; tone: keyof typeof statusColors };

const commonMarks = {
  ok: { icon: CircleCheck, tone: 'success' },
  waiting: { icon: Clock, tone: 'warning' },
  warning: { icon: TriangleAlert, tone: 'warning' },
  failed: { icon: CircleX, tone: 'error' },
  blocked: { icon: Ban, tone: 'error' },
  unchecked: { icon: CircleHelp, tone: 'neutral' },
  neutral: { icon: CircleMinus, tone: 'neutral' },
} satisfies Record<string, Mark>;
export type StatusKind = keyof typeof commonMarks;

export const checkMarks = {
  ok: 'ok',
  warning: 'warning',
  failed: 'failed',
  missing: 'failed',
  unknown: 'unchecked',
  skipped: 'neutral',
} as const satisfies Record<string, StatusKind>;

// Words: `status-words.json`. Keys: the status of a recipient („ohne“) and the values of the status filter („none“, „undeliverable“).
const none = { word: statusWords.none, icon: Tag, tone: 'neutral' } satisfies Mark & { word: string };
export const statusMarks: Record<string, Mark & { word: string }> = {
  subscribed: { word: statusWords.subscribed, ...commonMarks.ok },
  pending: { word: statusWords.pending, ...commonMarks.waiting },
  undeliverable: { word: statusWords.undeliverable, icon: MailX, tone: 'error' },
  unsubscribed: { word: statusWords.unsubscribed, ...commonMarks.neutral },
  cleaned: { word: statusWords.cleaned, icon: Ban, tone: 'neutral' },
  on_list: { word: 'angemeldet, auch unzustellbar', ...commonMarks.ok },
  joined: { word: 'neu dabei', icon: ArrowUp, tone: 'neutral' },
  everyone: { word: 'alle Adressen', icon: Users, tone: 'neutral' },
  ohne: none,
  none,
};

export const statusIcons: Record<string, Mark | undefined> = { ...commonMarks, ...statusMarks };
