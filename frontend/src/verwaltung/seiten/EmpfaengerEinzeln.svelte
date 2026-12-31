<script lang="ts">
  import { statusWords } from '../status-words';
  import { onMount } from 'svelte';
  import { ArrowLeft } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { anfrage, app, fassung, geheZu, href, zeit } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';
  import Meldung from '../Meldung.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Status from '../Status.svelte';
  import TagMarke from '../TagMarke.svelte';
  import ResubscribeDialog from '../ResubscribeDialog.svelte';
  import TagAssignDialog from '../TagAssignDialog.svelte';
  import DeleteContacts, { deletionMessage, deletionNotice, type ContactDeletion } from '../DeleteContacts.svelte';

  let { id }: { id: string } = $props();

  type Waiting = { id: number | null; name: string | null };
  type Kontakt = {
    id: number;
    email: string;
    status: string;
    herkunft: string;
    herkunft_text: string;
    einwilligung_version: string | null;
    consent_wording: string | null;
    /** Stands in for a missing wording. */
    consent_note?: string | null;
    angemeldet_am: string | null;
    anmelde_ip: string | null;
    bestaetigt_am: string | null;
    ohne_bestaetigung: boolean;
    bestaetigungs_ip: string | null;
    abgemeldet_am: string | null;
    angelegt: string;
    unzustellbar: boolean;
    /** Set when a confirmation mail did not arrive (subscribers are judged by their newsletters). */
    undeliverable_reason: string | null;
    undeliverable_since: string | null;
    new_address_failure: { reason: string; at: string } | null;
    /** Newsletters this address waits to confirm; `id` null: no subscription row, the default newsletter. */
    resend_newsletters: Waiting[];
    /** Mailbox or domain is missing, so the spelling may be wrong. */
    undeliverable_address_named: boolean | null;
    neue_adresse: string | null;
    neue_adresse_abgelaufen: boolean;
    note: string;
  };
  type Eintrag = { art: string; text: string; zeit: string; ip?: string | null; status?: string };
  type KontaktTag = { id: number; name: string; seit: string; herkunft: string };
  type Vormerkung = {
    tag_name: string;
    signup_at: string;
    confirmed_at: string | null;
    ohne_bestaetigung: boolean;
    widerrufen_at: string | null;
    quelle: string;
    einwilligung_version: string;
    einwilligung_text: string | null;
  };
  let k = $state<Kontakt | null>(null);
  let tags = $state<KontaktTag[]>([]);
  let vormerkungen = $state<Vormerkung[]>([]);
  type NewsletterTag = { name: string; state: 'active' | 'waiting' | 'unsubscribed'; without_confirmation?: boolean };
  let newsletterTag = $state<NewsletterTag | null>(null);
  // Only with several newsletters: one entry per subscription.
  type Subscription = {
    newsletter: string;
    status: string;
    signed_up_at: string | null;
    confirmed_how?: string;
    confirmed_at: string | null;
    unsubscribed_at: string | null;
    consent_wording: string | null;
    /** Stands in for a missing wording. */
    consent_note?: string | null;
  };
  let subscriptions = $state<Subscription[]>([]);
  type Proof = { status: string; consent_text_version: string | null; signup_at: string | null; confirmed_at: string | null };
  // What was sent to ask for the confirmation; latest first.
  let confirmationMails = $state<{ at: string; subject: string; text: string }[]>([]);
  let merged = $state<{ at: string; from: string; proofs: Proof[] }[]>([]);
  let tagFehler = $state<string | null>(null);
  let assigning = $state(false);
  let resubscribing = $state(false);
  let mistake = $state(false);
  // Only what the administration started itself can be taken back as a mistake; otherwise „Abmelden“ applies.
  const undoable = $derived(!!newsletterTag && k?.status !== 'unsubscribed' && (newsletterTag.state === 'waiting' || (newsletterTag.state === 'active' && !!newsletterTag.without_confirmation)));
  const darfTags = $derived(app.darf('kontakte.aendern'));
  let verlauf = $state<Eintrag[]>([]);
  let fehler = $state<string | null>(null);
  let nichtDa = $state(false);
  let aktionsfehler = $state<string | null>(null);
  let frage = $state(false);
  let laeuft = $state(false);
  let ok = $state<string | null>(null);
  let note = $state('');
  let noteError = $state<string | null>(null);
  let noteSaved = $state(false);
  const canNote = $derived(app.darf('kontakte.aendern'));

  async function saveNote() {
    laeuft = true;
    noteError = null;
    noteSaved = false;
    const r = await anfrage('POST', `recipients/${encodeURIComponent(id)}/note`, { note });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) {
      await laden();
      noteSaved = true;
    } else noteError = r.fehler;
  }

  /** Gone for good: back to the list, which says what happened. */
  function removed(d: ContactDeletion) {
    if (!d.deleted) {
      aktionsfehler = deletionMessage(d).text;
      return;
    }
    deletionNotice.value = deletionMessage(d);
    geheZu('/recipients');
  }

  async function laden() {
    fehler = null;
    const r = await anfrage<{ kontakt: Kontakt; verlauf: Eintrag[]; tags?: KontaktTag[]; vormerkungen?: Vormerkung[]; confirmation_mails?: typeof confirmationMails; merged?: typeof merged; newsletter_tag?: NewsletterTag | null; subscriptions?: Subscription[] }>('GET', `recipients/${encodeURIComponent(id)}`);
    if (r.status === 200) {
      k = r.daten.kontakt;
      note = k.note ?? '';
      verlauf = r.daten.verlauf;
      tags = r.daten.tags ?? [];
      vormerkungen = r.daten.vormerkungen ?? [];
      newsletterTag = r.daten.newsletter_tag ?? null;
      merged = r.daten.merged ?? [];
      subscriptions = r.daten.subscriptions ?? [];
      confirmationMails = r.daten.confirmation_mails ?? [];
    } else {
      nichtDa = r.status === 404;
      fehler = nichtDa ? 'Diesen Empfänger gibt es nicht.' : r.fehler;
    }
  }
  onMount(laden);

  async function removeMistake() {
    mistake = false;
    laeuft = true;
    ok = aktionsfehler = tagFehler = null;
    const r = await anfrage('POST', `recipients/${encodeURIComponent(id)}/tags`, { newsletter_tag: true, aktiv: false, reason: 'wrong' });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) await laden();
    else tagFehler = r.fehler;
  }

  async function tagSetzen(tag_id: number, aktiv: boolean) {
    laeuft = true;
    ok = aktionsfehler = tagFehler = null;
    const r = await anfrage('POST', `recipients/${encodeURIComponent(id)}/tags`, { tag_id, aktiv });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status === 200) await laden();
    else tagFehler = r.fehler;
  }

  let wechsel = $state(false);
  let neueEmail = $state('');
  let wechselFehler = $state<string | null>(null);
  /** The new address was deleted and blocked: it comes in only when the block is lifted on purpose. */
  let blockedAddress = $state<{ email: string; mayLift: boolean } | null>(null);

  async function adresse(email: string, unblock = false) {
    laeuft = true;
    ok = wechselFehler = aktionsfehler = null;
    const r = await anfrage<{ ergebnis: string; email?: string; gesperrt?: boolean; darf_aufheben?: boolean }>('POST', `recipients/${encodeURIComponent(id)}/address`, unblock ? { email, unblock: true } : { email });
    laeuft = false;
    if (r.abgebrochen) return;
    blockedAddress = null;
    if (r.status === 409 && r.daten.gesperrt) {
      blockedAddress = { email, mayLift: !!r.daten.darf_aufheben };
      return;
    }
    if (r.status === 200) {
      const ersetzt = k?.status === 'pending';
      wechsel = false;
      // Reload first, so message and note never contradict each other side by side.
      await laden();
      // Refused at once: the page says why, right below.
      if (r.daten.ergebnis === 'unzustellbar') return;
      if (r.daten.ergebnis === 'versand_fehlgeschlagen') {
        // A never confirmed address is already replaced; only adding it again sends a new mail then.
        aktionsfehler = `${ersetzt ? 'Adresse geändert' : 'Neue Adresse gespeichert'}, aber die Bestätigungs-Mail an ${r.daten.email} ließ sich nicht verschicken. Bitte den Mailserver prüfen und ${ersetzt ? 'die Adresse unter „Empfänger hinzufügen“ noch einmal eintragen, frühestens 15 Minuten nach dem letzten Versuch: Vorher geht unter Umständen keine Mail raus' : '„Adresse ändern“ noch einmal wählen'}.`;
        return;
      }
      ok =
        r.daten.ergebnis === 'verworfen'
          ? 'Die neue Adresse ist verworfen. Der Link aus der Mail gilt nicht mehr.'
          : `${ersetzt ? 'Adresse geändert. ' : ''}Bestätigungs-Mail an ${r.daten.email} verschickt.`;
    } else if (wechsel) wechselFehler = r.fehler;
    else aktionsfehler = r.fehler;
  }

  function changeAddress() {
    wechsel = true;
    neueEmail = '';
    wechselFehler = null;
    blockedAddress = null;
  }

  let choosing = $state(false);
  const waiting = $derived(app.darf('kontakte.anlegen') ? (k?.resend_newsletters ?? []) : []);

  /** With several waiting newsletters the person says which one the mail is for. */
  function askResend() {
    if (waiting.length > 1) choosing = true;
    else void resend(waiting[0]);
  }

  /** The same way as „Empfänger hinzufügen“, which sends a new mail to an address that waits for confirmation. */
  async function resend(target: Waiting) {
    choosing = false;
    laeuft = true;
    ok = aktionsfehler = null;
    const email = k!.email;
    // Only a mail that came back before can come back „again“.
    const returned = !!k!.undeliverable_reason;
    // Only with several newsletters does the page list subscriptions; only then the name says something.
    const which = subscriptions.length && target.name ? ` für „${target.name}“` : '';
    const r = await anfrage<{ bestaetigung_gesendet: boolean; grund?: string | null }>('POST', 'recipients', { email, ...(target.id ? { newsletter: target.id } : {}) });
    laeuft = false;
    if (r.abgebrochen) return;
    if (r.status !== 200) {
      aktionsfehler = r.fehler;
      return;
    }
    await laden();
    if (r.daten.bestaetigung_gesendet) ok = `Die Bestätigungs-Mail an ${email}${which} ist noch einmal raus. ${returned ? 'Kommt sie wieder zurück, steht das nach ein paar Minuten hier.' : 'Angemeldet ist die Adresse erst nach dem Klick auf den Link darin.'}`;
    else if (r.daten.grund === 'sperrfrist') aktionsfehler = 'Jetzt geht keine Bestätigungs-Mail raus: Zwischen zwei Versuchen liegen mindestens 15 Minuten, und je Adresse sind höchstens 5 Versuche in 24 Stunden möglich.';
    else if (r.daten.grund === 'versand_fehlgeschlagen') aktionsfehler = 'Die Bestätigungs-Mail ließ sich nicht verschicken. Bitte den Mailserver prüfen.';
    else if (r.daten.grund === 'unzustellbar') aktionsfehler = `Die Bestätigungs-Mail an ${email} wurde wieder sofort abgelehnt.`;
    else if (r.daten.grund === 'angemeldet') aktionsfehler = 'Es ging keine Mail raus: Die Adresse ist inzwischen bestätigt.';
    else aktionsfehler = 'Es ging keine weitere Mail raus.';
  }

  function undeliverableAdvice(c: NonNullable<typeof k>) {
    // Nothing can be sent or changed for an unsubscribed address, so the advice names no such step.
    if (c.status !== 'pending') return 'Die Person ist abgemeldet und bekommt keine Newsletter, Sie müssen nichts tun. Neu anmelden kann sie sich über das Anmeldeformular, auch mit einer anderen Adresse.';
    const check = c.undeliverable_address_named
      ? 'Bitte prüfen Sie die Schreibweise der Adresse.'
      : 'Fragen Sie die Person auf anderem Weg nach der Adresse oder versuchen Sie es später noch einmal.';
    return `${check} Newsletter gehen erst nach der Bestätigung an die Adresse.`;
  }

  async function abmelden() {
    laeuft = true;
    ok = aktionsfehler = null;
    const r = await anfrage('POST', `recipients/${encodeURIComponent(id)}/unsubscribe`);
    laeuft = false;
    frage = false;
    if (r.status === 200) {
      ok = 'Abgemeldet. Die Adresse bekommt keine Newsletter mehr.';
      await laden();
    } else aktionsfehler = r.fehler;
  }

  const punkt: Record<string, string> = {
    anmeldung: 'bg-muted-foreground',
    bestaetigung: 'bg-ok',
    abmeldung: 'bg-destructive',
    sendung: 'bg-brand',
    mitarbeiter: 'bg-warn',
    anfrage: 'bg-warn',
  };
</script>

{#snippet back()}
  <a class="page-back mb-4 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground" href={href('/recipients')}><ArrowLeft size={16} aria-hidden="true" />Alle Empfänger</a>
{/snippet}

{#if fehler}
  {@render back()}
  <h1 class="mb-6">Empfänger</h1>
  <Ladefehler text={fehler} erneut={laden} endgueltig={nichtDa} />
{:else if !k}
  {@render back()}
  <h1 class="mb-6">Empfänger</h1>
  <div class="page-scroll"><Laden form="formular" /></div>
{:else}
  {@render back()}
  <div class="mb-4 flex flex-wrap items-end justify-between gap-4">
    <div class="min-w-0">
      <!-- A long address breaks before the @, not in the middle of the domain. -->
      <h1 class="wrap-anywhere">{k.email.slice(0, k.email.lastIndexOf('@'))}<wbr />{k.email.slice(k.email.lastIndexOf('@'))}</h1>
      <div class="flex items-center gap-2" data-testid="status-head"><Status status={k.status} unzustellbar={k.unzustellbar} unsubscribed={k.status === 'unsubscribed'} withWord /></div>
    </div>
    <div class="flex flex-wrap gap-2">
      <!-- With a returned mail the button sits next to the reason below. -->
      {#if waiting.length && !k.undeliverable_reason}
        <Button variant="outline" disabled={laeuft} onclick={askResend}>Bestätigungs-Mail erneut senden</Button>
      {/if}
      <!-- „ohne“: no subscription, so nothing to unsubscribe; the person changes the address by signing up again. -->
      {#if k.status !== 'unsubscribed' && k.status !== 'cleaned' && k.status !== 'ohne'}
        {#if app.darf('kontakte.aendern')}
          <!-- With a returned mail the button sits next to the reason below. -->
          {#if !k.undeliverable_reason}<Button variant="outline" onclick={changeAddress}>Adresse ändern</Button>{/if}
        {/if}
        {#if app.darf('kontakte.abmelden')}
          <Button variant="outline" onclick={() => (frage = true)}>Empfänger abmelden</Button>
        {/if}
      {/if}
      {#if k.status === 'unsubscribed' && app.darf('kontakte.aendern')}
        <Button variant="outline" onclick={() => (resubscribing = true)}>Wieder anmelden</Button>
      {/if}
      {#if app.darf('kontakte.loeschen')}
        <DeleteContacts ids={[k.id]} count={1} emails={[k.email]} ondone={removed} />
      {/if}
    </div>
  </div>
  {#if app.darf('superadmin')}
    <div class="mb-4"><Assign type="recipient" ids={[k.id]} what={`Empfänger ${k.email}`} ondone={() => geheZu('/recipients')} /></div>
  {/if}
  {#if ok}<div class="mb-4"><Meldung art="ok">{ok}</Meldung></div>{/if}
  {#if aktionsfehler}<div class="mb-4"><Meldung>{aktionsfehler}</Meldung></div>{/if}
  {#if k.undeliverable_reason}
    <div class="mb-4" data-testid="undeliverable">
      <Meldung art="warnung">
        <p class="m-0 font-semibold">{k.undeliverable_reason}.</p>
        <p class="m-0 mt-1">Die Bestätigungs-Mail kam nicht an ({zeit(k.undeliverable_since)}). {undeliverableAdvice(k)}</p>
        <div class="mt-2 flex flex-wrap gap-2">
          {#if app.darf('kontakte.aendern') && (k.status === 'pending')}
            <Button size="sm" disabled={laeuft} onclick={changeAddress}>Adresse ändern</Button>
          {/if}
          {#if waiting.length}
            <Button variant="outline" size="sm" disabled={laeuft} onclick={askResend}>Bestätigungs-Mail erneut senden</Button>
          {/if}
        </div>
      </Meldung>
    </div>
  {/if}
  {#if k.neue_adresse}
    <div class="mb-4">
      <Meldung art="warnung">
        <p class="m-0 break-words">
          {#if k.new_address_failure}
            Neue Adresse {k.neue_adresse}: {k.new_address_failure.reason}. Die Bestätigungs-Mail kam nicht an ({zeit(k.new_address_failure.at)}). Der Newsletter geht weiter an die bisherige Adresse. Für einen neuen Versuch „Adresse ändern“ wählen.
          {:else if k.neue_adresse_abgelaufen}
            Der Bestätigungs-Link für {k.neue_adresse} ist abgelaufen. Der Newsletter geht weiter an die bisherige Adresse. Für einen neuen Versuch „Adresse ändern“ wählen.
          {:else}
            Neue Adresse {k.neue_adresse} wartet auf Bestätigung. Bis dahin geht der Newsletter an die bisherige Adresse.
          {/if}
        </p>
        {#if app.darf('kontakte.aendern')}
          <Button class="mt-2" variant="outline" size="sm" disabled={laeuft} onclick={() => adresse(k!.email)}>Neue Adresse verwerfen</Button>
        {/if}
      </Meldung>
    </div>
  {/if}
  {#if k.status === 'cleaned' && app.darf('kontakte.anlegen')}
    <p class="mb-4 text-sm text-muted-foreground">Gibt es eine neue Adresse? Dann in der Liste <a class="underline hover:text-foreground" href={href('/recipients')}>Empfänger</a> mit „Empfänger hinzufügen“ eintragen.</p>
  {/if}

  <div class="page-scroll">
  <div class="mb-6 grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
    <section class="rounded-xl border p-5" aria-labelledby="tags">
      <h2 id="tags" class="text-base">Tags</h2>
      {#if tags.length || newsletterTag}
        <div class="flex flex-wrap gap-2">
          {#if newsletterTag}
            <TagMarke name={newsletterTag.name} newsletter state={newsletterTag.state} gesperrt={laeuft} entfernen={darfTags && undoable ? () => (mistake = true) : undefined} />
          {/if}
          {#each tags as t (t.id)}
            <TagMarke name={t.name} gesperrt={laeuft} entfernen={darfTags ? () => tagSetzen(t.id, false) : undefined} />
          {/each}
        </div>
        {#if newsletterTag?.state === 'active' && newsletterTag.without_confirmation}
          <p class="mt-2 mb-0 text-xs text-muted-foreground">„{newsletterTag.name}“ wurde ohne Bestätigung zugeordnet.</p>
        {/if}
        {#each tags.filter((t) => t.herkunft !== 'formular') as t (t.id)}
          <!-- Where the tag comes from changes nothing for a subscriber; without a subscription only an own entry counts. -->
          <p class="mt-2 mb-0 text-xs text-muted-foreground">„{t.name}“ {t.herkunft === 'unconfirmed' ? 'wurde ohne Bestätigung zugeordnet.' : `${t.herkunft === 'import' ? 'wurde aus Mailchimp übernommen' : `wurde ${t.herkunft === 'assistent' ? 'vom Assistenten' : 'von Hand'} gesetzt`}.${k.status === 'subscribed' ? '' : ' Ohne Newsletter-Abo erreicht ein Versand an diesen Tag die Person nicht.'}`}</p>
        {/each}
      {:else}
        <p class="m-0 text-sm text-muted-foreground">Noch keine Tags an dieser Adresse.</p>
      {/if}
      {#if tagFehler}<div class="mt-3"><Meldung>{tagFehler}</Meldung></div>{/if}
      {#if !darfTags}
        <p class="mt-3 mb-0 text-sm text-muted-foreground">Sie dürfen Tags ansehen, aber nicht ändern.</p>
      {:else}
        <Button variant="outline" class="mt-4" onclick={() => (assigning = true)}>Tag setzen</Button>
      {/if}
    </section>
    <section class="rounded-xl border p-5" aria-labelledby="vormerkungen">
      <h2 id="vormerkungen" class="text-base">Eintragungen zu Tags</h2>
      {#if vormerkungen.length === 0}
        <p class="m-0 text-sm text-muted-foreground">Keine Eintragungen über die Website.</p>
      {:else}
        <ul class="m-0 flex list-none flex-col gap-4 p-0">
          {#each vormerkungen as v, i (i)}
            <li class="text-sm [overflow-wrap:anywhere]">
              <p class="m-0"><strong>{v.tag_name}</strong> · {v.confirmed_at ? `bestätigt am ${zeit(v.confirmed_at)}` : v.ohne_bestaetigung ? (v.einwilligung_version === 'staff' ? 'ohne Bestätigung zugeordnet' : 'ohne Bestätigungs-Mail eingetragen') : 'wartet auf die Bestätigung der Anmeldung'}{v.widerrufen_at ? ` · ausgetragen am ${zeit(v.widerrufen_at)}` : ''}</p>
              {#if !v.einwilligung_version.startsWith('weg-') && v.einwilligung_version !== 'staff'}<p class="m-0 text-xs text-muted-foreground">Fassung der Einwilligung: {v.einwilligung_version}</p>{/if}
              {#if v.einwilligung_text}<p class="m-0 text-xs text-muted-foreground">Wortlaut: {v.einwilligung_text}</p>{/if}
            </li>
          {/each}
        </ul>
      {/if}
    </section>
    <section class="rounded-xl border p-5 lg:col-span-2" aria-labelledby="note">
      <h2 id="note" class="text-base">Notiz</h2>
      {#if canNote}
        <form onsubmit={(e) => { e.preventDefault(); void saveNote(); }} class="grid gap-3">
          <Feld id="note-text" titel="Notiz zu dieser Adresse" hinweis="Nur für Sie und Ihr Team. Die Person sieht die Notiz nie." fehler={noteError}>
            <Textarea id="note-text" rows={3} maxlength={2000} bind:value={note} oninput={() => { noteSaved = false; noteError = null; }} aria-describedby={noteError ? 'note-text-hinweis note-text-fehler' : 'note-text-hinweis'} />
          </Feld>
          <div class="flex flex-wrap items-center gap-3">
            <Button type="submit" class="justify-self-start" disabled={laeuft || note.trim() === (k.note ?? '').trim()}>{laeuft ? 'Wird gespeichert …' : 'Notiz speichern'}</Button>
            {#if noteSaved}<span class="text-sm text-muted-foreground" role="status">Notiz gespeichert.</span>{/if}
          </div>
        </form>
      {:else if k.note}
        <p class="m-0 text-sm whitespace-pre-line [overflow-wrap:anywhere]">{k.note}</p>
        <p class="mt-2 mb-0 text-xs text-muted-foreground">Sie dürfen die Notiz ansehen, aber nicht ändern.</p>
      {:else}
        <p class="m-0 text-sm text-muted-foreground">Keine Notiz an dieser Adresse.</p>
      {/if}
    </section>
  </div>

  <div class="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
    <section class="rounded-xl border p-5" aria-labelledby="nachweis">
      <h2 id="nachweis" class="text-base">Einwilligung</h2>
      {#if subscriptions.length}
        <ul class="m-0 flex list-none flex-col gap-4 p-0 text-sm" data-testid="subscriptions">
          {#each subscriptions as x (x.newsletter)}
            <li class="[overflow-wrap:anywhere]">
              <p class="m-0 flex flex-wrap items-center gap-2"><strong>{x.newsletter}</strong> <Status status={x.status} withWord /></p>
              <p class="m-0 mt-1 text-muted-foreground">Eingetragen {zeit(x.signed_up_at)}{x.confirmed_at ? ` · bestätigt ${zeit(x.confirmed_at)}${x.confirmed_how ?? ''}` : ''}{x.unsubscribed_at ? ` · abgemeldet ${zeit(x.unsubscribed_at)}` : ''}</p>
              {#if x.consent_wording}<p class="m-0 whitespace-pre-line text-muted-foreground">Zugestimmt zu: „{x.consent_wording}“</p>{:else if x.consent_note}<p class="m-0 text-muted-foreground">{x.consent_note}</p>{/if}
            </li>
          {/each}
        </ul>
      {:else if k.status === 'ohne'}
        <p class="m-0 text-sm text-muted-foreground">Für den Newsletter nicht angemeldet. Nachweise zu Tags stehen unter „Eintragungen zu Tags“.</p>
      {:else}
      <dl class="m-0 grid grid-cols-[auto_1fr] gap-x-4 gap-y-2 text-sm">
        <dt class="text-muted-foreground">Eingetragen am</dt><dd class="m-0">{zeit(k.angemeldet_am)}{k.anmelde_ip ? ` · IP‑Adresse ${k.anmelde_ip}` : ''}</dd>
        <dt class="text-muted-foreground">Bestätigt</dt><dd class="m-0">{#if k.ohne_bestaetigung}Nein, ohne Bestätigungs-Mail angemeldet{:else}{zeit(k.bestaetigt_am)}{k.bestaetigungs_ip ? ` · IP‑Adresse ${k.bestaetigungs_ip}` : ''}{/if}</dd>
        <dt class="text-muted-foreground">Einwilligungstext</dt><dd class="m-0 whitespace-pre-line [overflow-wrap:anywhere]">{k.consent_wording ? `„${k.consent_wording}“` : [k.consent_note, k.einwilligung_version || !k.consent_note ? fassung(k.einwilligung_version) : ''].filter(Boolean).join(' · ')}</dd>
        {#if k.abgemeldet_am}<dt class="text-muted-foreground">Abgemeldet</dt><dd class="m-0">{zeit(k.abgemeldet_am)}</dd>{/if}
      </dl>
      {/if}
      {#each confirmationMails as m, i (i)}
        <details class="mt-3 text-sm" data-testid="confirmation-mail">
          <summary class="min-h-11 cursor-pointer content-center font-medium">Bestätigungs-Mail vom {zeit(m.at)}</summary>
          <p class="mt-1 mb-2 font-medium [overflow-wrap:anywhere]">{m.subject}</p>
          <p class="m-0 whitespace-pre-line text-muted-foreground [overflow-wrap:anywhere]">{m.text}</p>
          <p class="mt-2 mb-0 text-xs text-muted-foreground">So ging die Mail raus. Die geheimen Teile der Links sind weggelassen.</p>
        </details>
      {/each}
    </section>
    {#if merged.length}
      <section class="rounded-xl border p-5" aria-labelledby="merged">
        <h2 id="merged" class="text-base">Zusammengeführte Einwilligungen</h2>
        <ul class="m-0 flex list-none flex-col gap-3 p-0 text-sm">
          {#each merged as m, i (i)}
            <li>
              <p class="m-0 font-medium">Am {zeit(m.at)} mit dem Eintrag von „{m.from}“ zusammengeführt</p>
              {#each m.proofs as p, j (j)}
                <p class="m-0 mt-1 text-muted-foreground">{j === 0 ? `Eintrag von „${m.from}“` : 'Vorhandener Eintrag'}: eingetragen {zeit(p.signup_at)}{p.confirmed_at ? `, bestätigt ${zeit(p.confirmed_at)}` : ''} · Einwilligungstext {fassung(p.consent_text_version)}</p>
              {/each}
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    <section class="rounded-xl border p-5" aria-labelledby="verlauf">
      <h2 id="verlauf" class="text-base">Verlauf</h2>
      <p class="m-0 text-sm"><ObjectHistory type="contact" id={k.id} back={`/recipients/${k.id}`} backLabel="zum Empfänger" linkOnly /></p>
      {#if verlauf.length === 0}
        <p class="text-sm text-muted-foreground">Noch keine Einträge.</p>
      {:else}
        <ol class="m-0 list-none border-l p-0 pl-5">
          {#each verlauf as v, i (i)}
            <li class="relative pb-4 last:pb-0">
              <span class="absolute top-2 -left-[25px] size-2.5 rounded-full {punkt[v.art] ?? 'bg-muted-foreground'}" aria-hidden="true"></span>
              <div class="text-sm [overflow-wrap:anywhere]">{v.text}</div>
              <div class="text-xs text-muted-foreground">{zeit(v.zeit)}{v.ip ? ` · IP‑Adresse ${v.ip}` : ''}</div>
            </li>
          {/each}
        </ol>
      {/if}
    </section>
  </div>
  </div>
{/if}

<Dialog.Root bind:open={frage}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Empfänger abmelden?</Dialog.Title>
      <Dialog.Description>{k?.email} bekommt danach keine Newsletter mehr. {app.darf('kontakte.aendern') ? 'Über „Wieder anmelden“ geht das später auch von hier aus.' : 'Wieder anmelden kann sich die Person selbst über das Anmeldeformular.'} Die Adresse bleibt mit Einwilligungsnachweis als „abgemeldet“ in der Liste; ganz entfernen lässt sie sich mit „Löschen“.</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (frage = false)}>Abbrechen</Button>
      <Button variant="destructive" disabled={laeuft} onclick={abmelden}>{laeuft ? 'Wird abgemeldet …' : 'Empfänger abmelden'}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={choosing}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>Für welchen Newsletter?</Dialog.Title>
      <Dialog.Description class="break-words">{k?.email} hat mehrere {statusWords.pending}e Anmeldungen. Jede Bestätigungs-Mail gilt für einen Newsletter.</Dialog.Description>
    </Dialog.Header>
    <div class="grid gap-2">
      {#each waiting as w (w.id)}
        <Button variant="outline" class="h-auto min-h-11 whitespace-normal" onclick={() => resend(w)}>{w.name}</Button>
      {/each}
    </div>
    <Dialog.Footer>
      <Button variant="ghost" onclick={() => (choosing = false)}>Abbrechen</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={wechsel}>
  <Dialog.Content class="sm:max-w-md">
    <form onsubmit={(e) => { e.preventDefault(); adresse(neueEmail.trim()); }} novalidate class="grid gap-4">
      <Dialog.Header>
        <Dialog.Title>Adresse ändern</Dialog.Title>
        <Dialog.Description class="break-words">
          {#if k?.status === 'pending'}
            {k.email} ist noch {statusWords.pending} und wird sofort ersetzt. Die neue Adresse bekommt eine Bestätigungs-Mail.
          {:else}
            Die neue Adresse bekommt eine Bestätigungs-Mail. Bis zur Bestätigung geht der Newsletter weiter an {k?.email}.
          {/if}
        </Dialog.Description>
      </Dialog.Header>
      <Feld id="wechsel-email" titel="Neue E-Mail-Adresse" fehler={wechselFehler}>
        <Input id="wechsel-email" type="email" autocomplete="off" required bind:value={neueEmail} oninput={() => { wechselFehler = null; blockedAddress = null; }} aria-invalid={wechselFehler ? 'true' : undefined} aria-describedby={wechselFehler ? 'wechsel-email-fehler' : undefined} />
      </Feld>
      {#if blockedAddress}
        <Meldung art="warnung">
          <p class="m-0 font-medium">{blockedAddress.email} wurde gelöscht und gesperrt, damit die Adresse nicht wieder eingetragen wird.</p>
          <p class="mt-1 mb-0">{blockedAddress.mayLift ? 'Hat die Person selbst darum gebeten, diese Adresse wieder zu nutzen? Dann die Sperre aufheben. Sie bekommt wie immer eine Bestätigungs-Mail.' : 'Die Sperre aufheben darf nur, wer Empfänger löschen darf.'}</p>
        </Meldung>
      {/if}
      <Dialog.Footer>
        <Button type="button" variant="outline" onclick={() => (wechsel = false)}>Abbrechen</Button>
        {#if blockedAddress?.mayLift}
          <Button type="button" disabled={laeuft} onclick={() => adresse(blockedAddress!.email, true)}>{laeuft ? 'Wird gesendet …' : 'Sperre aufheben und Mail senden'}</Button>
        {:else}
          <Button type="submit" disabled={laeuft || !neueEmail.trim() || !!blockedAddress}>{laeuft ? 'Wird gesendet …' : 'Bestätigungs-Mail senden'}</Button>
        {/if}
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>

{#if k && darfTags}
  <ResubscribeDialog bind:open={resubscribing} contacts={[Number(id)]} count={1} email={k.email} done={(o, confirmation) => { ok = confirmation === 'email' ? (o.queued ? `Die Bestätigungs-Mail ist unterwegs. Angemeldet ist ${k!.email} erst nach dem Klick auf den Link.` : `Es ging keine Mail raus. ${o.skipped_text}`) : o.assigned ? `${k!.email} ist wieder angemeldet, ohne Mail. Das steht im Protokoll.` : `Nichts geändert. ${o.skipped_text}`; void laden(); }} />
  <TagAssignDialog bind:open={assigning} contacts={[Number(id)]} count={1} email={k.email} done={(o, confirmation) => { ok = confirmation === 'email' ? (o.queued ? `Die Bestätigungs-Mail für „${o.name}“ ist unterwegs.` : `Es ging keine Mail raus. ${o.skipped_text}`) : o.assigned ? `„${o.name}“ ist zugeordnet, ohne Mail.` : `Nichts geändert. ${o.skipped_text}`; void laden(); }} />
  <Dialog.Root bind:open={mistake}>
    <Dialog.Content class="sm:max-w-md">
      <Dialog.Header>
        <Dialog.Title>Falsch zugeordnet?</Dialog.Title>
        <Dialog.Description>„{newsletterTag?.name}“ wird von dieser Adresse genommen und lässt sich später wieder setzen. Will die Person den Newsletter nicht mehr, nehmen Sie stattdessen „Abmelden“.</Dialog.Description>
      </Dialog.Header>
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (mistake = false)}>Abbrechen</Button>
        <Button onclick={removeMistake}>Zuordnung entfernen</Button>
      </Dialog.Footer>
    </Dialog.Content>
  </Dialog.Root>
{/if}
