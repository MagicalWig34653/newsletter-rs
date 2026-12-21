export type TemplateInfo = {
  id: number;
  name: string;
  subject: string | null;
  newsletter_id: number;
  /** Name of the newsletter, only when the customer has several. */
  newsletter: string | null;
  updated: string;
  blocks: boolean;
  editable: boolean;
};
