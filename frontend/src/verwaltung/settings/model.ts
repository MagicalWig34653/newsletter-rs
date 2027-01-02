// What the settings page shows: its data, the categories, the search index and where the former anchors now live.
import type { LinkAddress } from '../LinkAddressCard.svelte';

export type Choice = { id: number; name: string; width: number; src: string };
export type LinkPreview = {
  title: string;
  default_title: string;
  description: string | null;
  image: { src: string; large: boolean } | null;
  domain: string;
};
export type Data = {
  absender: string;
  einwilligung_version: string;
  bestaetigungsmail: boolean;
  /** Key of the standard newsletter's confirmation mail (page „Mails an Leser“). */
  confirm_mail: string | null;
  /** Key of the standard newsletter's signup page (page „Mails an Leser“). */
  signup_mail: string | null;
  texte: { thema: string };
  versuche: number;
  rueckmeldung_an: number;
  kunde: {
    name: string;
    anmeldeseite: string;
    signup_page: boolean;
    already_subscribed_mail: boolean;
    akzentfarbe: string;
    datenschutz_url: string | null;
    impressum_url: string | null;
    contact?: Record<string, string>;
    website: boolean;
    font?: string;
    logo_src?: string | null;
    logo_dark_src?: string | null;
  };
  link_address: LinkAddress;
  /** Only with the right to change them. */
  eigene?: Record<string, string | number | null>;
  logo_choices?: Choice[];
  link_preview: LinkPreview;
  /** Path the reader pages live below (`/c/<key>`, empty for the first newsletter). */
  symbol_prefix: string;
};

/** Placeholder values while loading: only their length counts, they are never shown as text. */
export const EXAMPLE: Data = {
  absender: 'Beispielpraxis',
  symbol_prefix: '',
  einwilligung_version: '2026-12',
  bestaetigungsmail: true,
  confirm_mail: null,
  signup_mail: null,
  texte: { thema: '' },
  versuche: 4,
  rueckmeldung_an: 0,
  kunde: { name: 'Beispielpraxis', anmeldeseite: 'https://newsletter.beispielpraxis.example.test/anmeldung', signup_page: true, already_subscribed_mail: true, akzentfarbe: '#0054a3', datenschutz_url: null, impressum_url: null, contact: {}, website: false },
  link_preview: { title: 'Beispielpraxis', default_title: 'Beispielpraxis', description: null, image: null, domain: 'newsletter.beispielpraxis.example.test' },
  link_address: { mode: 'system', host: null, url: '', system_url: '', system_host: '', earlier_hosts: [], website_url: null, website_key: false },
};

export const FONTS = [
  { value: 'sans', label: 'Ohne Serifen (Standard)', css: 'system-ui, -apple-system, "Segoe UI", sans-serif' },
  { value: 'serif', label: 'Mit Serifen (Georgia)', css: "Georgia, 'Times New Roman', serif" },
  { value: 'verdana', label: 'Verdana (breit, gut lesbar)', css: 'Verdana, Geneva, sans-serif' },
];

export type CategoryId = 'branding' | 'signup' | 'sending' | 'contact' | 'deletion' | 'assign' | 'admin-appearance';
export type Category = { id: CategoryId; title: string; summary: string; /** Only for who manages the installation. */ admin?: boolean; /** Only with this right. */ right?: string };
export const CATEGORIES: Category[] = [
  { id: 'branding', title: 'Branding', summary: 'Logo, Farbe, Schrift' },
  { id: 'signup', title: 'Anmeldung', summary: 'Seite, Bestätigung, Thema' },
  { id: 'sending', title: 'Versand', summary: 'Grenzen, Berichte, Tests' },
  { id: 'contact', title: 'Kontakt und Rechtliches', summary: 'Fuß der Mails und Seiten' },
  { id: 'deletion', title: 'Löschfristen', summary: 'Alte Adressen von selbst löschen', right: 'kontakte.loeschen' },
  { id: 'assign', title: 'Zuweisen', summary: 'An anderen Newsletter', admin: true },
  { id: 'admin-appearance', title: 'Aussehen der Verwaltung', summary: 'Name, Logo, Farbe', admin: true },
];

/** Every setting once: [category, element id on that page, name, further words the search knows]. */
export const SETTINGS: [CategoryId, string, string, string][] = [
  ['branding', 'logo-image', 'Logo (hell)', 'bild zeichen marke'],
  ['branding', 'logo-dark', 'Logo für dunklen Hintergrund', 'dunkelmodus bild'],
  ['branding', 'farbe', 'Akzentfarbe', 'farbe knöpfe verweise'],
  ['branding', 'font', 'Schrift', 'schriftart font'],
  ['branding', 'symbol', 'Symbol (Browser-Tab und Home-Bildschirm)', 'favicon icon zeichen'],
  ['branding', 'share', 'Vorschau beim Teilen von Links', 'opengraph titel beschreibung bild messenger soziale netze'],
  ['signup', 'signup-page', 'Anmeldeseite an oder aus', 'adresse seite'],
  ['signup', 'bestaetigungsmail', 'Bestätigungs-Mail', 'double opt-in bestätigen'],
  ['signup', 'already-subscribed-mail', 'Mail „Sie sind bereits angemeldet“', 'schon angemeldet erneut doppelt eintragen'],
  ['signup', 'signup-editor', 'Anmeldeseite bearbeiten', 'überschrift einleitung knopf beschriftung einwilligung text bilder'],
  ['signup', 'thema', 'Thema', 'willkommen'],
  ['signup', 'link-address', 'Adresse in E-Mails', 'domain eigene adresse website sdk schlüssel'],
  ['signup', 'website', 'Anmeldung über die eigene Website', 'anbindung schlüssel php'],
  ['sending', 'absender', 'Absender', 'mailserver postfach'],
  ['sending', 'grenzen', 'Zustellversuche je Mail', 'grenzen wiederholen'],
  ['sending', 'rueckmeldung', 'Bericht nach dem Versand an', 'rückmeldung adressen'],
  ['sending', 'pruefadressen', 'Test-Mails des Assistenten an', 'prüfadressen test'],
  ['contact', 'contact_name', 'Kontaktdaten', 'name einrichtung straße ort telefon e-mail website fuß'],
  ['contact', 'datenschutz', 'Link zur Datenschutzerklärung', 'rechtliches'],
  ['contact', 'impressum', 'Link zum Impressum', 'rechtliches'],
  ['deletion', 'deletion-years', 'Löschfristen', 'automatisch löschen abgemeldet unbestätigt datenschutz jahre aufbewahrung'],
  ['assign', 'zuweisen', 'Newsletter zuweisen', 'anderer newsletter verschieben'],
  ['admin-appearance', 'admin-name', 'Name, Logo und Symbol der Verwaltung', 'app icon anmeldung aussehen farbe'],
];

/** Anchors of the former single page. */
export const FORMER_ANCHORS: Record<string, CategoryId> = {
  absender: 'sending',
  grenzen: 'sending',
  adressen: 'sending',
  texte: 'signup',
  aendern: 'signup',
  website: 'signup',
  'link-address': 'signup',
  logo: 'branding',
  contact: 'contact',
  zuweisen: 'assign',
};
for (const [category, id] of SETTINGS) FORMER_ANCHORS[id] ??= category;

/** `color`, darkened until white text on it is readable (the same rule as on pages and in mails). */
export function readable(color: string): { color: string; hard: boolean } {
  const rgb = /^#[0-9a-f]{6}$/i.test(color) ? [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16)) : [0, 84, 163];
  const luminance = (c: number[]) => {
    const [r, g, b] = c.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const hard = 1.05 / (luminance(rgb) + 0.05) < 4.5;
  let shade = rgb;
  for (let i = 1; i <= 50 && 1.05 / (luminance(shade) + 0.05) < 4.5; i++) shade = rgb.map((v) => Math.round(v * (1 - i / 50)));
  return { color: `#${shade.map((v) => v.toString(16).padStart(2, '0')).join('')}`, hard };
}
