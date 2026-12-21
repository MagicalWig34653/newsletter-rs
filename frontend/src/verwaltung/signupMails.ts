// Shapes of the admin API for signup mails (`/verwaltung/api/signup-mails`) and their words for people.

export type MailState = 'default' | 'draft' | 'own';

export type MailSummary = {
  key: string;
  newsletter_id: number;
  kind: 'confirm' | 'welcome';
  label: string;
  /** Name of the newsletter as readers see it. */
  name: string;
  state: MailState;
  enabled: boolean;
  /** False while the newsletter's switch „Bestätigungs-Mail“ is off: then neither mail goes out. */
  sent: boolean;
  subject: string;
};

/** An earlier version; `published_at` is empty for a change that was never published. */
export type Version = {
  id: number;
  subject: string;
  text: string;
  html: string | null;
  published_at: string | null;
  published_by: string | null;
  replaced_at: string;
};

export type Template = { subject: string; text: string; html: string | null };

export type MailDetail = MailSummary & {
  current: Template;
  draft: Template | null;
  draft_tested: boolean;
  default: Template;
  placeholders: { code: string; label: string; required: boolean }[];
  fixed_parts: string;
  published_at: string | null;
  published_by: string | null;
  /** Sent back on save, so a newer change by someone else is noticed. */
  revision: string;
  versions: Version[];
  /** Links the footer lacks because the settings have none: „Impressum“, „Datenschutzerklärung“. */
  missing_legal: string[];
};

export function stateLabel(state: MailState): string {
  if (state === 'own') return 'Eigener Text';
  if (state === 'draft') return 'Änderung noch nicht übernommen';
  return 'Standardtext';
}
