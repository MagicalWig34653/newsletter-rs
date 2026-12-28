// One symbol and one colour group per recipient status, shared by the list, the page of one address and the status
// filter. The shapes differ, so the status is readable without colour. Colours are tokens (tokens.css).
import { Ban, CircleCheck, CircleMinus, Clock, MailX, Tag } from '@lucide/svelte';

const subscribed = { word: 'angemeldet', icon: CircleCheck, tone: 'text-(--status-subscribed)' };
const pending = { word: 'unbestätigt', icon: Clock, tone: 'text-(--status-pending)' };
const undeliverable = { word: 'unzustellbar', icon: MailX, tone: 'text-(--status-undeliverable)' };
const unsubscribed = { word: 'abgemeldet', icon: CircleMinus, tone: 'text-(--status-inactive)' };
const cleaned = { word: 'dauerhaft ausgeschlossen', icon: Ban, tone: 'text-(--status-inactive)' };
const none = { word: 'kein Newsletter', icon: Tag, tone: 'text-(--status-inactive)' };

// Keys: the status of a recipient („ohne“) and the values of the status filter („none“, „undeliverable“).
export const statusMarks: Record<string, typeof subscribed> = {
  subscribed,
  pending,
  undeliverable,
  unsubscribed,
  cleaned,
  ohne: none,
  none,
};
