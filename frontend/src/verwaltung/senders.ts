/** Shared types of the pages „Absender“ (card CE415332). */

export type DnsState = 'ready' | 'incomplete' | 'unchecked';

export type SenderStatusInfo = {
  state: DnsState;
  /** Titles of missing, incorrect or advisory records, e.g. „DKIM“. */
  missing: string[];
  /** Advisory records among the incomplete entries. */
  warnings?: string[];
  /** Records present but not confirmed from here (row „offen“); they may still be right. */
  unconfirmed: string[];
  checked_at: string | null;
};

export type Sender = {
  id: number;
  name: string;
  address: string;
  domain: string;
  reply_to: string;
  mail_server: { id: number; bezeichnung: string };
  dkim_mode: 'own' | 'provider';
  dkim_selector: string | null;
  standard: boolean;
  used_here: boolean;
  in_use: number;
  assigned_to?: string[];
  status: SenderStatusInfo;
};

export type ServerChoice = { id: number; bezeichnung: string; standard?: boolean };

export type RecordStatus = 'ok' | 'warning' | 'failed' | 'missing' | 'unknown' | 'skipped';

export type DnsEntry = { type: string; name: string; value: string | null; hint: string | null };

export type DnsRecord = {
  id: string;
  title: string;
  status: RecordStatus;
  message: string;
  found: string[];
  entry: DnsEntry | null;
  /** Not needed for sending (MX: only for replies). */
  optional: boolean;
};

export type DnsReport = { domain: string; records: DnsRecord[]; status: SenderStatusInfo };

/** The part after the @, lower case; empty while there is none. */
export function domainOf(address: string): string {
  const at = address.trim().lastIndexOf('@');
  return at > 0 ? address.trim().slice(at + 1).replace(/\.$/, '').toLowerCase() : '';
}
