import { AtSign, BookUser, Building2, FileCode, History, House, Image, LayoutTemplate, MailCheck, PencilLine, Send, Server, ServerCog, Settings, Tag, Upload, UsersRound } from '@lucide/svelte';

export type Bereich = {
  id: string;
  pfad: string;
  titel: string;
  beschreibung: string;
  gruppe: 'Newsletter' | 'Verwaltung';
  recht: string;
  icon: typeof House;
};

/** Seiten der Leiste; ein Eintrag erscheint nur mit dem Recht dazu. */
export const BEREICHE: Bereich[] = [
  { id: 'uebersicht', pfad: '/', titel: 'Übersicht', beschreibung: 'Zahlen und Warnungen auf einen Blick', gruppe: 'Newsletter', recht: 'kontakte.lesen', icon: House },
  { id: 'empfaenger', pfad: '/empfaenger', titel: 'Empfänger', beschreibung: 'Wer den Newsletter bekommt und wer nicht', gruppe: 'Newsletter', recht: 'kontakte.lesen', icon: BookUser },
  { id: 'tags', pfad: '/tags', titel: 'Tags', beschreibung: 'Merkmale an Adressen, zum Beispiel für den Kartenverkauf', gruppe: 'Newsletter', recht: 'kontakte.lesen', icon: Tag },
  { id: 'forms', pfad: '/formulare', titel: 'Formulare', beschreibung: 'Anmeldeformulare für die Website, je mit eigenem Tag', gruppe: 'Newsletter', recht: 'kontakte.lesen', icon: FileCode },
  { id: 'signup-mails', pfad: '/mails-an-leser', titel: 'Mails an Leser', beschreibung: 'Anmelde-Mails, Systemmail und Bestätigungsseiten je Newsletter', gruppe: 'Newsletter', recht: 'newsletter.verwalten', icon: MailCheck },
  { id: 'entwuerfe', pfad: '/drafts', titel: 'Entwürfe', beschreibung: 'Schreiben, Vorschau, Test-Mail und Freigabe', gruppe: 'Newsletter', recht: 'versand.lesen', icon: PencilLine },
  { id: 'vorlagen', pfad: '/templates', titel: 'Vorlagen', beschreibung: 'Fertige Entwürfe zum Wiederverwenden', gruppe: 'Newsletter', recht: 'versand.lesen', icon: LayoutTemplate },
  { id: 'versaende', pfad: '/campaigns', titel: 'Versände', beschreibung: 'Was verschickt wurde: Stand und Berichte', gruppe: 'Newsletter', recht: 'versand.lesen', icon: Send },
  { id: 'media', pfad: '/media', titel: 'Medien', beschreibung: 'Bilder für Mails, jedes mit festem Link', gruppe: 'Newsletter', recht: 'versand.lesen', icon: Image },
  { id: 'import', pfad: '/import', titel: 'Import', beschreibung: 'Adressen aus Mailchimp übernehmen', gruppe: 'Newsletter', recht: 'import.ausfuehren', icon: Upload },
  { id: 'personen', pfad: '/personen', titel: 'Personen & Rechte', beschreibung: 'Wer die Verwaltung nutzt und was er darf', gruppe: 'Verwaltung', recht: 'benutzer.verwalten', icon: UsersRound },
  { id: 'mailserver', pfad: '/mailserver', titel: 'Mailserver', beschreibung: 'Postausgang: Server, Zugang, Grenzen', gruppe: 'Verwaltung', recht: 'mailserver.verwalten', icon: Server },
  { id: 'senders', pfad: '/senders', titel: 'Absender', beschreibung: 'Name, Adresse und DNS-Einträge der Domain', gruppe: 'Verwaltung', recht: 'mailserver.verwalten', icon: AtSign },
  { id: 'newsletter', pfad: '/newsletter', titel: 'Newsletter', beschreibung: 'Newsletter anlegen, stilllegen und löschen', gruppe: 'Verwaltung', recht: 'superadmin', icon: Building2 },
  { id: 'server', pfad: '/server', titel: 'Server', beschreibung: 'Assistenten-Zugang, Foto-Quellen, Proxys', gruppe: 'Verwaltung', recht: 'superadmin', icon: ServerCog },
  { id: 'protokoll', pfad: '/audit-log', titel: 'Protokoll', beschreibung: 'Wer wann was getan hat', gruppe: 'Verwaltung', recht: 'benutzer.verwalten', icon: History },
  { id: 'einstellungen', pfad: '/einstellungen', titel: 'Einstellungen', beschreibung: 'Anmeldeseite und Versand', gruppe: 'Verwaltung', recht: 'einstellungen.lesen', icon: Settings },
];

/** Alte Adresse der gemeinsamen Seite „Versände“ (vor der Trennung in Entwürfe und Versände): bleibt gültig. */
export const ALTER_VERSAND_PFAD = '/versaende';

/** Earlier address of the page „Newsletter“ (it was „Kunden“): stays valid. */
const OLD_NEWSLETTER_PATH = '/kunden';

export function bereichZu(teil: string): Bereich | undefined {
  if (teil === '/') return BEREICHE[0];
  if (teil === OLD_NEWSLETTER_PATH) return BEREICHE.find((b) => b.id === 'newsletter');
  if (teil === ALTER_VERSAND_PFAD || teil.startsWith(`${ALTER_VERSAND_PFAD}/`)) return BEREICHE.find((b) => b.id === 'versaende');
  return BEREICHE.find((b) => b.pfad !== '/' && (teil === b.pfad || teil.startsWith(`${b.pfad}/`)));
}

/** Personen & Rechte ist auch mit nur `gruppen.verwalten` erreichbar. */
export function sichtbar(b: Bereich, darf: (r: string) => boolean): boolean {
  if (b.id === 'personen') return darf('benutzer.verwalten') || darf('gruppen.verwalten');
  return darf(b.recht);
}
