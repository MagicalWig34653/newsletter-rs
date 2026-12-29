/** What "Text ändern" holds that is not stored yet; the mail editor hands this out through the context 'mail-typed'. */
export type Typed = { state: 'typing' | 'failed'; flush: () => Promise<boolean> };
export type ReportTyped = (typed: Typed | null) => void;
/** Handed out through the context 'mail-typed-left': what was still on its way when "Text ändern" went away. */
export type ReportLeft = (stored: Promise<boolean>) => void;
