/** What "Text ändern" holds that is not stored yet; the mail editor hands this out through the context 'mail-typed'. */
export type Typed = { state: 'typing' | 'failed'; flush: () => Promise<boolean> };
export type ReportTyped = (typed: Typed | null) => void;
