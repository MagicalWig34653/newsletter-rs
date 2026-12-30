// Plain German sentences about the HTML of the sign-up forms (card 656D40E8), shared by the page „Formulare“ and the
// editor.

export type Effect = 'changes' | 'not_embedded' | 'on_website' | 'own_template';
export type FormEffect = {
  id: number;
  name: string;
  effect: Effect;
  /** The code on the website asks for the fields, so it can show a draft. */
  embedded: boolean;
  /** Where the last preview link led. */
  page: string | null;
};

/** The way from fields on the website to fields from here. */
export const SWITCH = 'Umstellen können Sie das beim Formular unter „Bearbeiten“, „Wo steht das Formular?“.';

const names = (forms: FormEffect[]) => {
  const quoted = forms.map((f) => `„${f.name}“`);
  return quoted.length > 1 ? `${quoted.slice(0, -1).join(', ')} und ${quoted.at(-1)}` : quoted[0];
};

const of = (forms: FormEffect[], effect: Effect) => forms.filter((f) => f.effect === effect);

/** Under the title of the newsletter's template: what publishing means for each form. */
export function effectSummary(forms: FormEffect[]): string {
  if (!forms.length) return 'Sie gilt für jedes Formular dieses Newsletters, das Sie anlegen.';
  const changes = of(forms, 'changes');
  const first = changes.length ? `Beim Veröffentlichen ändert sich ${names(changes)}.` : 'Beim Veröffentlichen ändert sich auf Ihrer Website noch nichts.';
  const clauses: { who: FormEffect[]; what: string }[] = [
    { who: of(forms, 'not_embedded'), what: 'noch den alten Code' },
    { who: of(forms, 'on_website'), what: 'die Felder auf der Website' },
    { who: of(forms, 'own_template'), what: 'eine eigene Vorlage' },
  ].filter((c) => c.who.length);
  if (!clauses.length) return first;
  // „„A“ hat noch den alten Code, „B“ eine eigene Vorlage.“: the verb is said once while the number stays the same.
  const rest = clauses.map((c, i) => {
    const verb = i && c.who.length > 1 === clauses[i - 1].who.length > 1 ? '' : c.who.length > 1 ? 'haben ' : 'hat ';
    return `${names(c.who)} ${verb}${c.what}`;
  });
  // Nothing changes anywhere: say where that can be changed.
  const way = !changes.length && of(forms, 'on_website').length ? ` ${SWITCH}` : '';
  return `${first} ${rest.join(', ')}.${way}`;
}

/** The question before publishing the newsletter's template. */
export function publishQuestion(forms: FormEffect[]): string {
  const changes = of(forms, 'changes');
  const parts = [changes.length ? `Auf Ihrer Website ändert sich sofort: ${names(changes)}.` : 'Auf Ihrer Website ändert sich noch nichts.'];
  const old = of(forms, 'not_embedded');
  if (old.length) parts.push(`${names(old)} ${old.length > 1 ? 'bleiben, wie sie sind' : 'bleibt, wie es ist'}, bis Sie dort den neuen Code eingefügt haben.`);
  const fixed = of(forms, 'on_website');
  if (fixed.length) parts.push(`${names(fixed)} ${fixed.length > 1 ? 'haben' : 'hat'} die Felder auf der Website und ${fixed.length > 1 ? 'bleiben' : 'bleibt'} auch.`);
  const own = of(forms, 'own_template');
  if (own.length) parts.push(`${names(own)} ${own.length > 1 ? 'haben' : 'hat'} eine eigene Vorlage und ${own.length > 1 ? 'bleiben' : 'bleibt'} auch.`);
  return `${parts.join(' ')} Die bisherige Fassung können Sie unter „Vorherige Version“ wiederherstellen.`;
}

/** Where the own HTML of one form shows. */
export function ownSummary(effect: Effect, inUse: boolean): string {
  const start = inUse
    ? 'Gilt nur für dieses Formular. Änderungen an der Vorlage des Newsletters kommen hier nicht mehr an.'
    : 'Gilt nur für dieses Formular, sobald Sie veröffentlichen. Änderungen an der Vorlage des Newsletters kommen dann hier nicht mehr an.';
  if (effect === 'on_website') return `${start} Die Felder stehen auf Ihrer Website: Diese Vorlage wirkt erst, wenn die Felder aus dem Newslettersystem kommen. ${SWITCH}`;
  if (effect === 'not_embedded') return `${start} Auf der Website ist noch der alte Code: Diese Vorlage wirkt erst mit dem neuen.`;
  return start;
}
