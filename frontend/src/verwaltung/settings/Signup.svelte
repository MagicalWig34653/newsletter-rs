<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { app, href, oderStrich } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import MailSchalter from '../MailSchalter.svelte';
  import Meldung from '../Meldung.svelte';
  import { categoryForm } from './form.svelte';
  import type { Data } from './model';
  import SaveBar from './SaveBar.svelte';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const text = (key: string) => String(d.eigene?.[key] ?? '');
  const form = categoryForm(
    () => ({ signup_page: d.kunde.signup_page, bestaetigungsmail: d.bestaetigungsmail, already_subscribed_mail: d.kunde.already_subscribed_mail, thema: text('thema') }),
    () => reload(),
  );
  const f = form.values;
  /** Address of the signup page's editor, for people who may change it. */
  const signupLink = $derived(d.signup_mail && app.darf('newsletter.verwalten') ? href(`/reader-mails/${d.signup_mail}`) : null);
  /** Address of the confirmation mail's text, for people who may change it. */
  const mailLink = $derived(d.confirm_mail && app.darf('newsletter.verwalten') ? href(`/reader-mails/${d.confirm_mail}`) : null);
  /** Text of the mail "Sie sind bereits angemeldet": the same key scheme as the confirmation mail. */
  const knownLink = $derived(mailLink?.replace(/-confirm$/, '-already_subscribed') ?? null);
</script>

<div class="grid gap-4">
  <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="aendern">
    <div>
      <h2 id="aendern" class="text-base">Anmeldung</h2>
      <p class="m-0 text-sm text-muted-foreground [overflow-wrap:anywhere]">
        Anmeldeseite:
        {#if d.kunde.signup_page}<a class="laden-wert underline underline-offset-2" href={d.kunde.anmeldeseite} target="_blank" rel="noopener">{d.kunde.anmeldeseite}</a>{:else}ausgeschaltet{/if}
      </p>
    </div>
    {#if d.eigene}
      <form id="signup-form" class="grid gap-4" onsubmit={form.save} novalidate>
        <MailSchalter
          id="signup-page"
          title="Anmeldeseite"
          bind:an={f.signup_page}
          wenn_an="Unter der Adresse oben kann man sich anmelden."
          wenn_aus="Die Adresse zeigt die Seite „Seite nicht gefunden“, ohne Formular. Anmelden kann man sich weiter über Ihre Formulare; Links zum Bestätigen und Abmelden in E-Mails funktionieren wie bisher. Prüfen Sie vorher, ob Ihre Website noch auf die Anmeldeseite verlinkt."
        />
        <MailSchalter
          id="bestaetigungsmail"
          bind:an={f.bestaetigungsmail}
          wenn_an="Wer sich anmeldet, bekommt eine E-Mail und ist erst nach dem Klick darin angemeldet. Gilt für die Anmeldeseite und das Formular der Website."
          wenn_aus="Wer sich anmeldet, ist sofort angemeldet. Es geht keine Mail raus, auch keine Begrüßung. Zeitpunkt, IP-Adresse und Fassung der Einwilligung werden weiter gespeichert; dass die Adresse der Person gehört, ist aber nicht nachgewiesen. Wer sich früher abgemeldet hat, bekommt weiterhin die Bestätigungs-Mail."
        />
        {#if mailLink}<a class="-mt-2 self-start text-sm underline underline-offset-2" href={mailLink}>Text der Bestätigungs-Mail bearbeiten</a>{/if}
        {#if !f.bestaetigungsmail}
          <Meldung art="warnung">
            Ohne Bestätigungs-Mail braucht die Anmeldeseite eine bestandene Sicherheitsprüfung.
            Schalten Sie diese für jede verwendete Adresse unter
            <a class="underline underline-offset-2" href={href('/bot-protection')}>Schutz vor Bots</a> (Reiter „Formulare und Seiten“)
            ein. Bis dahin werden dort Anmeldungen abgewiesen.
          </Meldung>
        {/if}
        <MailSchalter
          id="already-subscribed-mail"
          title="Mail „Sie sind bereits angemeldet“"
          bind:an={f.already_subscribed_mail}
          wenn_an="Wer schon angemeldet ist und sich erneut einträgt, bekommt diese Mail, höchstens einmal in 24 Stunden. Gilt für die Anmeldeseite, die Website und Formulare ohne Tag. Formulare mit Tag schicken sie immer."
          wenn_aus="Wer schon angemeldet ist und sich erneut über die Anmeldeseite, die Website oder ein Formular ohne Tag einträgt, bekommt keine Mail. Formulare mit Tag schicken sie weiterhin."
        />
        {#if knownLink}<a id="already-subscribed-text" class="-mt-2 self-start text-sm underline underline-offset-2" href={knownLink}>Text der Mail „Sie sind bereits angemeldet“ bearbeiten</a>{/if}
        {#if signupLink}<p id="signup-editor" class="m-0 text-sm">Überschrift, Texte, Bilder, Einwilligung und Knopf: <a class="underline underline-offset-2" href={signupLink}>Anmeldeseite bearbeiten</a></p>{/if}
        <Feld id="thema" titel="Thema" hinweis={`Steht nicht auf der Anmeldeseite, sondern nach der Bestätigung (Seite und Willkommens-Mail): „… erhalten Sie unseren Newsletter mit ${f.thema.trim() || d.texte.thema || '…'}.“`}>
          <Input id="thema" autocomplete="off" placeholder={d.texte.thema} bind:value={f.thema} />
        </Feld>
      </form>
    {:else}
      <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr] [&>dd]:m-0">
        <dt class="text-muted-foreground">Thema</dt><dd><span class="laden-wert">{oderStrich(d.texte.thema)}</span></dd>
        <dt class="text-muted-foreground">Anmeldeseite</dt><dd><span class="laden-wert">{d.kunde.signup_page ? 'An: Unter der Adresse oben kann man sich anmelden.' : 'Aus: Die Adresse zeigt die Seite „Seite nicht gefunden“, ohne Formular.'}</span></dd>
        <dt class="text-muted-foreground">Bestätigungs-Mail</dt><dd><span class="laden-wert">{d.bestaetigungsmail ? 'An: Anmeldungen gelten erst nach dem Klick in der Mail.' : 'Aus: Anmeldungen gelten sofort, ohne Mail.'}</span>{#if mailLink} <a class="underline underline-offset-2" href={mailLink}>Text der Mail ansehen</a>{/if}</dd>
        <dt class="text-muted-foreground">Mail „Sie sind bereits angemeldet“</dt><dd><span class="laden-wert">{d.kunde.already_subscribed_mail ? 'An: Wer sich erneut einträgt, bekommt sie.' : 'Aus: Nur Formulare mit Tag schicken sie.'}</span></dd>
      </dl>
    {/if}
  </section>

  <!-- Both moved to "Domains & Website" (card 5F17216F); former anchors and the search end here. -->
  <p id="website" class="m-0 rounded-xl border p-5 text-sm">
    <span id="link-address">„Adresse in E-Mails“ und „Anmeldung über die eigene Website“ stehen jetzt unter</span>
    {#if app.darf('kunde.verwalten')}<a class="underline underline-offset-2" href={href('/domains-and-website')}>Domains & Website</a>.
    {:else}„Domains & Website“. Ändern kann sie, wer den Newsletter verwaltet.{/if}
  </p>

  {#if d.eigene}<SaveBar {form} formId="signup-form" />{/if}
</div>
