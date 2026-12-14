import { BookUser, Building2, House, Mail, Server, ServerCog, Settings, Upload, UsersRound } from '@lucide/svelte';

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
  { id: 'versaende', pfad: '/versaende', titel: 'Versände', beschreibung: 'Entwürfe, Freigabe und Berichte', gruppe: 'Newsletter', recht: 'versand.lesen', icon: Mail },
  { id: 'import', pfad: '/import', titel: 'Import', beschreibung: 'Adressen aus Mailchimp übernehmen', gruppe: 'Newsletter', recht: 'import.ausfuehren', icon: Upload },
  { id: 'personen', pfad: '/personen', titel: 'Personen & Rechte', beschreibung: 'Benutzer, Gruppen und Protokoll', gruppe: 'Verwaltung', recht: 'benutzer.verwalten', icon: UsersRound },
  { id: 'mailserver', pfad: '/mailserver', titel: 'Mailserver', beschreibung: 'Postausgang und Absender', gruppe: 'Verwaltung', recht: 'mailserver.verwalten', icon: Server },
  { id: 'kunden', pfad: '/kunden', titel: 'Kunden', beschreibung: 'Kunden anlegen und umbenennen', gruppe: 'Verwaltung', recht: 'superadmin', icon: Building2 },
  { id: 'server', pfad: '/server', titel: 'Server', beschreibung: 'Assistenten-Zugang, Foto-Quellen, Proxys', gruppe: 'Verwaltung', recht: 'superadmin', icon: ServerCog },
  { id: 'einstellungen', pfad: '/einstellungen', titel: 'Einstellungen', beschreibung: 'Anmeldeseite und Versand', gruppe: 'Verwaltung', recht: 'einstellungen.lesen', icon: Settings },
];

export function bereichZu(teil: string): Bereich | undefined {
  if (teil === '/') return BEREICHE[0];
  return BEREICHE.find((b) => b.pfad !== '/' && (teil === b.pfad || teil.startsWith(`${b.pfad}/`)));
}

/** Personen & Rechte ist auch mit nur `gruppen.verwalten` erreichbar. */
export function sichtbar(b: Bereich, darf: (r: string) => boolean): boolean {
  if (b.id === 'personen') return darf('benutzer.verwalten') || darf('gruppen.verwalten');
  return darf(b.recht);
}
