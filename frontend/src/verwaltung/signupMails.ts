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
  subject: string;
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
};

export function stateLabel(state: MailState): string {
  if (state === 'own') return 'Eigener Text';
  if (state === 'draft') return 'Änderung noch nicht übernommen';
  return 'Standardtext';
}
