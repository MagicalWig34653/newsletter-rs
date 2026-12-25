<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { tick } from 'svelte';
  import { app, href, oderStrich } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import ConfirmDialog from '../ConfirmDialog.svelte';
  import LinkAddressCard from '../LinkAddressCard.svelte';
  import MailSchalter from '../MailSchalter.svelte';
  import Meldung from '../Meldung.svelte';
  import { categoryForm } from './form.svelte';
  import type { Data } from './model';
  import SaveBar from './SaveBar.svelte';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const text = (key: string) => String(d.eigene?.[key] ?? '');
  const form = categoryForm(
    () => ({ signup_page: d.kunde.signup_page, bestaetigungsmail: d.bestaetigungsmail, thema: text('thema') }),
    () => reload(),
  );
  const f = form.values;
  /** "Adresse in E-Mails" is a row until it is to be changed; the search and old links open it. */
  let asking = $state(false);
  let addressOpen = $state(location.hash === '#link-address');
  async function openAddress(open: boolean) {
    addressOpen = open;
    await tick();
    document.getElementById(open ? 'link-address-close' : 'link-address-change')?.focus();
  }
  /** Address of the signup page's editor, for people who may change it. */
  const signupLink = $derived(d.signup_mail && app.darf('newsletter.verwalten') ? href(`/reader-mails/${d.signup_mail}`) : null);
  /** Address of the confirmation mail's text, for people who may change it. */
  const mailLink = $derived(d.confirm_mail && app.darf('newsletter.verwalten') ? href(`/reader-mails/${d.confirm_mail}`) : null);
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
          wenn_aus="Die Adresse zeigt nur „Diese Seite gibt es nicht“. Anmelden kann man sich weiter über Ihre Formulare; Links zum Bestätigen und Abmelden in E-Mails funktionieren wie bisher. Prüfen Sie vorher, ob Ihre Website noch auf die Anmeldeseite verlinkt."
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
        {#if signupLink}<p id="signup-editor" class="m-0 text-sm">Überschrift, Texte, Bilder, Einwilligung und Knopf: <a class="underline underline-offset-2" href={signupLink}>Anmeldeseite bearbeiten</a></p>{/if}
        <Feld id="thema" titel="Thema" hinweis={`Steht nicht auf der Anmeldeseite, sondern nach der Bestätigung (Seite und Willkommens-Mail): „… erhalten Sie unseren Newsletter mit ${f.thema.trim() || d.texte.thema || '…'}.“`}>
          <Input id="thema" autocomplete="off" placeholder={d.texte.thema} bind:value={f.thema} />
        </Feld>
      </form>
    {:else}
      <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr] [&>dd]:m-0">
        <dt class="text-muted-foreground">Thema</dt><dd><span class="laden-wert">{oderStrich(d.texte.thema)}</span></dd>
        <dt class="text-muted-foreground">Anmeldeseite</dt><dd><span class="laden-wert">{d.kunde.signup_page ? 'An: Unter der Adresse oben kann man sich anmelden.' : 'Aus: Die Adresse zeigt nur „Diese Seite gibt es nicht“.'}</span></dd>
        <dt class="text-muted-foreground">Bestätigungs-Mail</dt><dd><span class="laden-wert">{d.bestaetigungsmail ? 'An: Anmeldungen gelten erst nach dem Klick in der Mail.' : 'Aus: Anmeldungen gelten sofort, ohne Mail.'}</span>{#if mailLink} <a class="underline underline-offset-2" href={mailLink}>Text der Mail ansehen</a>{/if}</dd>
      </dl>
    {/if}
  </section>

  <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="website">
    <h2 id="website" class="text-base">Eigene Website und Adresse</h2>
    {#if d.eigene}
      <div class="flex flex-wrap items-center justify-between gap-2 text-sm">
        <div class="min-w-0">
          <span id={addressOpen ? undefined : 'link-address'} class="block font-medium">Adresse in E-Mails</span>
          <span class="laden-wert block text-muted-foreground [overflow-wrap:anywhere]">{d.link_address.url || d.kunde.anmeldeseite}</span>
        </div>
        {#if addressOpen}
          <Button id="link-address-close" type="button" variant="ghost" class="min-h-10" onclick={() => openAddress(false)}>Schließen</Button>
        {:else}
          <Button id="link-address-change" type="button" variant="outline" class="min-h-10" aria-label="Adresse in E-Mails ändern" onclick={() => openAddress(true)}>Ändern</Button>
        {/if}
      </div>
    {/if}
    {#if addressOpen || !d.eigene}<LinkAddressCard value={d.link_address} editable={!!d.eigene} saved={reload} />{/if}
    <div class="flex flex-wrap items-center justify-between gap-2 border-t pt-4 text-sm">
      <div class="min-w-0">
        <span class="block font-medium">Schlüssel für die Website</span>
        <span class="laden-wert block text-muted-foreground">{d.kunde.website ? 'Ein Schlüssel ist eingerichtet.' : 'Noch kein Schlüssel eingerichtet.'}</span>
        <span class="block text-xs text-muted-foreground">Nur nötig, wenn die Website die PHP-Bibliothek benutzt. Die Schlüsseldatei gibt es bei „Adresse in E-Mails“, Weg „Über Ihre Website (SDK)“.</span>
      </div>
      {#if d.kunde.website && d.eigene}
        <Button type="button" variant="outline" class="min-h-10" disabled={form.running} onclick={() => (asking = true)}>Anbindung entfernen</Button>
      {/if}
    </div>
  </section>

  {#if d.eigene}<SaveBar {form} formId="signup-form" />{/if}
</div>
<ConfirmDialog bind:open={asking} title="Anbindung der Website entfernen?" action="Anbindung entfernen" text="Der Schlüssel der Website gilt dann nicht mehr. Anmeldungen über die Website werden abgewiesen, bis eine neue Schlüsseldatei eingerichtet ist."
  onconfirm={() => void form.send({ website_schluessel: '' }, 'Die Anbindung der Website ist entfernt.')} />
