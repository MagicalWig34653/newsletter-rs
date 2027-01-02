// Shapes of the admin API for mails and pages to readers (`/admin/api/signup-mails`, cards DD603CB1 and
// 336C5489) and their words for people.
import type { Block } from './mail-editor/blocks';

export type MailState = 'default' | 'draft' | 'own';
export type Kind =
  | 'confirm'
  | 'welcome'
  | 'unsubscribe_link'
  | 'already_subscribed'
  | 'page_signup'
  | 'page_pending'
  | 'page_confirmed'
  | 'page_unsubscribed'
  | 'page_link_expired'
  | 'page_pending_all'
  | 'page_signed_up'
  | 'page_confirm'
  | 'page_already'
  | 'page_unsub'
  | 'page_unsub_request'
  | 'page_unsub_sent'
  | 'page_unsub_invalid'
  | 'page_closed'
  | 'page_busy'
  | 'page_busy_unsub'
  | 'page_error'
  | 'page_not_found'
  | 'page_tag_confirm'
  | 'page_tag_confirmed'
  | 'page_tag_leave'
  | 'page_tag_left'
  | 'page_tag_invalid'
  | 'access_notice'
  | 'invitation'
  | 'send_report'
  | 'signin_reset'
  | 'signin_recovery'
  | 'signin_code'
  | 'new_device'
  | 'account_locked'
  | 'address_confirm'
  | 'address_changed'
  | 'delete_code'
  | 'sender_probe'
  | 'server_test'
  | 'page_list_gone'
  | 'page_form_gone'
  | 'page_form_failed'
  | 'page_test_mail'
  | 'page_form_limit'
  | 'page_form_partial';
export type Section = 'signup' | 'system' | 'pages' | 'states' | 'team' | 'account' | 'installation';

export type MailSummary = {
  key: string;
  newsletter_id: number;
  kind: Kind;
  label: string;
  section: Section;
  /** A page readers see in the browser: no HTML, "Vorschau" instead of a test mail. */
  is_page: boolean;
  /** Name of the newsletter as readers see it. */
  name: string;
  state: MailState;
  enabled: boolean;
  /** False while the newsletter's switch „Bestätigungs-Mail“ is off: then neither mail goes out. */
  sent: boolean;
  /** Subject of a mail, heading of a page. */
  subject: string;
};

/** An earlier version; `published_at` is empty for a change that was never published. */
export type Version = {
  id: number;
  subject: string;
  text: string;
  html: string | null;
  blocks: Block[] | null;
  published_at: string | null;
  published_by: string | null;
  replaced_at: string;
};

export type Template = { subject: string; text: string; html: string | null; blocks: Block[] | null };

export interface CanvasFrame {
  logo: { src: string; alt: string; width: number; height: number } | null;
  /** Footer paragraphs as HTML, built by the server like under the sent mail. */
  footer: string;
  font: string;
  sender: string;
}

export type MailDetail = MailSummary & {
  current: Template;
  /** The fixed frame around the blocks on the canvas. */
  frame: CanvasFrame;
  draft: Template | null;
  draft_tested: boolean;
  default: Template;
  placeholders: { code: string; label: string; required: boolean }[];
  fixed_parts: string;
  /** Mails only: what the lines from the settings say. */
  footer_defaults?: { reason: string; contact: string; legal: string };
  /** The link the footer brings by itself, as its placeholder. */
  footer_link?: string | null;
  /** "Neuer Abmelde-Link" only: the button stands once per newsletter a reader subscribes. */
  several_newsletters?: boolean;
  /** Imprint or privacy policy are set but no longer shown in the mail. */
  legal_removed?: boolean;
  published_at: string | null;
  published_by: string | null;
  /** Sent back on save, so a newer change by someone else is noticed. */
  revision: string;
  versions: Version[];
  /** Links the footer lacks because the settings have none: „Impressum“, „Datenschutzerklärung“. */
  missing_legal: string[];
};

export const sections: { id: Section; title: string; hint: string }[] = [
  { id: 'signup', title: 'Anmeldung', hint: 'Die Mails nach dem Eintragen und nach dem Klick auf den Bestätigungslink.' },
  { id: 'system', title: 'Systemmails', hint: 'Mails, die Leser selbst anfordern.' },
  { id: 'pages', title: 'Seiten', hint: 'Die Anmeldeseite und was Leser im Browser sehen, nachdem sie sich eingetragen, bestätigt oder abgemeldet haben.' },
  { id: 'team', title: 'Mails ans Team', hint: 'Mails an Personen, die in der Verwaltung mitarbeiten, nicht an Leser.' },
  { id: 'states', title: 'Weitere Seiten', hint: 'Bestätigen, Abmelden, Vormerkung und was Leser sehen, wenn etwas nicht geht. Gilt für alle Newsletter.' },
  { id: 'account', title: 'Anmeldung und Zugang', hint: 'Mails zum Anmelden in der Verwaltung und Test-Mails zum Versand.' },
  { id: 'installation', title: 'Seiten ohne Newsletter', hint: 'Was Leser sehen, wenn ein Link oder Formular zu keinem Newsletter mehr gehört.' },
];

export function stateLabel(state: MailState): string {
  if (state === 'own') return 'Eigener Text';
  if (state === 'draft') return 'Änderung noch nicht übernommen';
  return 'Standardtext';
}
