import { AtSign, BookUser, Building2, FileCode, Globe, History, House, Image, LayoutTemplate, MailCheck, PencilLine, Send, Server, ServerCog, Settings, ShieldCheck, Tag, Upload, UsersRound } from '@lucide/svelte';

export const MENU_GROUPS = ['', 'Adressen', 'E-Mails', 'Verwaltung'] as const;
export type MenuGroup = (typeof MENU_GROUPS)[number];

export type Bereich = {
  id: string;
  pfad: string;
  titel: string;
  beschreibung: string;
  /** Heading in the menu; the overview stands alone above the groups. */
  group: MenuGroup;
  recht: string;
  icon: typeof House;
};

/** Pages of the sidebar; an entry appears only with the right for it. */
export const BEREICHE: Bereich[] = [
  { id: 'uebersicht', pfad: '/', titel: 'Übersicht', beschreibung: 'Zahlen und Warnungen auf einen Blick', group: '', recht: 'kontakte.lesen', icon: House },
  { id: 'empfaenger', pfad: '/recipients', titel: 'Empfänger', beschreibung: 'Wer den Newsletter bekommt und wer nicht', group: 'Adressen', recht: 'kontakte.lesen', icon: BookUser },
  { id: 'tags', pfad: '/tags', titel: 'Tags', beschreibung: 'Merkmale an Adressen, zum Beispiel für den Kartenverkauf', group: 'Adressen', recht: 'kontakte.lesen', icon: Tag },
  { id: 'forms', pfad: '/forms', titel: 'Formulare', beschreibung: 'Anmeldeformulare für die Website, je mit eigenem Tag', group: 'Adressen', recht: 'kontakte.lesen', icon: FileCode },
  { id: 'import', pfad: '/import', titel: 'Import', beschreibung: 'Adressen aus Mailchimp übernehmen', group: 'Adressen', recht: 'import.ausfuehren', icon: Upload },
  { id: 'entwuerfe', pfad: '/drafts', titel: 'Entwürfe', beschreibung: 'Schreiben, Vorschau, Test-Mail und Freigabe', group: 'E-Mails', recht: 'versand.lesen', icon: PencilLine },
  { id: 'versaende', pfad: '/campaigns', titel: 'Versände', beschreibung: 'Was verschickt wurde: Stand und Berichte', group: 'E-Mails', recht: 'versand.lesen', icon: Send },
  { id: 'vorlagen', pfad: '/templates', titel: 'Vorlagen', beschreibung: 'Fertige Entwürfe zum Wiederverwenden', group: 'E-Mails', recht: 'versand.lesen', icon: LayoutTemplate },
  { id: 'media', pfad: '/media', titel: 'Medien', beschreibung: 'Bilder für Mails, jedes mit festem Link', group: 'E-Mails', recht: 'versand.lesen', icon: Image },
  { id: 'signup-mails', pfad: '/reader-mails', titel: 'Mails an Leser', beschreibung: 'Anmelde-Mails, Systemmail und Bestätigungsseiten je Newsletter', group: 'E-Mails', recht: 'newsletter.verwalten', icon: MailCheck },
  { id: 'senders', pfad: '/senders', titel: 'Absender', beschreibung: 'Name, Adresse und DNS-Einträge der Domain', group: 'Verwaltung', recht: 'mailserver.verwalten', icon: AtSign },
  { id: 'personen', pfad: '/people', titel: 'Personen & Rechte', beschreibung: 'Wer die Verwaltung nutzt und was er darf', group: 'Verwaltung', recht: 'benutzer.verwalten', icon: UsersRound },
  { id: 'mailserver', pfad: '/mail-servers', titel: 'Mailserver', beschreibung: 'Postausgang: Server, Zugang, Grenzen', group: 'Verwaltung', recht: 'mailserver.verwalten', icon: Server },
  { id: 'domains', pfad: '/domains-and-website', titel: 'Domains & Website', beschreibung: 'Domains mit DNS-Einträgen, Adresse in E-Mails, Website', group: 'Verwaltung', recht: 'kunde.verwalten', icon: Globe },
  { id: 'newsletter', pfad: '/newsletter', titel: 'Newsletter', beschreibung: 'Namen, Anlegen und Stilllegen', group: 'Verwaltung', recht: 'newsletter.bearbeiten', icon: Building2 },
  { id: 'server', pfad: '/server', titel: 'Server', beschreibung: 'Assistenten-Zugang, Foto-Quellen, Proxys', group: 'Verwaltung', recht: 'superadmin', icon: ServerCog },
  { id: 'protokoll', pfad: '/audit-log', titel: 'Protokoll', beschreibung: 'Wer wann was getan hat', group: 'Verwaltung', recht: 'benutzer.verwalten', icon: History },
  { id: 'bot-protection', pfad: '/bot-protection', titel: 'Schutz vor Bots', beschreibung: 'Formulare, Grenzen und abgewiesene Anmeldungen', group: 'Verwaltung', recht: 'einstellungen.lesen', icon: ShieldCheck },
  { id: 'einstellungen', pfad: '/settings', titel: 'Einstellungen', beschreibung: 'Branding, Anmeldung, Versand, Kontakt', group: 'Verwaltung', recht: 'einstellungen.lesen', icon: Settings },
];

export function bereichZu(teil: string): Bereich | undefined {
  if (teil === '/') return BEREICHE[0];
  return BEREICHE.find((b) => b.pfad !== '/' && (teil === b.pfad || teil.startsWith(`${b.pfad}/`)));
}

/** Personen & Rechte is also reachable with only `gruppen.verwalten`. */
export function sichtbar(b: Bereich, darf: (r: string) => boolean): boolean {
  if (b.id === 'personen') return darf('benutzer.verwalten') || darf('gruppen.verwalten');
  // The domain cards need `mailserver.verwalten`, address and website `kunde.verwalten`: either shows the page.
  if (b.id === 'domains') return darf('kunde.verwalten') || darf('mailserver.verwalten');
  return darf(b.recht);
}

/**
 * Paths that are views of one page, chosen with a switch or a category list on it: the page stays when one of them
 * changes into another. `null` for every other path.
 */
export function viewsOf(path: string): 'settings' | 'people' | null {
  if (/^\/settings(\/|$)/.test(path)) return 'settings';
  return /^\/people(\/roles)?$/.test(path) ? 'people' : null;
}
