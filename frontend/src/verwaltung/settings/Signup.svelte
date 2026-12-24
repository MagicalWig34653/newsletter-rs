<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import { app, href, oderStrich } from '../api.svelte';
  import Feld from '../Feld.svelte';
  import LinkAddressCard from '../LinkAddressCard.svelte';
  import MailSchalter from '../MailSchalter.svelte';
  import Meldung from '../Meldung.svelte';
  import { categoryForm } from './form.svelte';
  import type { Data } from './model';
  import SaveBar from './SaveBar.svelte';

  let { d, reload }: { d: Data; reload: () => Promise<void> } = $props();
  const text = (key: string) => String(d.eigene?.[key] ?? '');
  const form = categoryForm(
    () => ({ signup_page: d.kunde.signup_page, bestaetigungsmail: d.bestaetigungsmail, ueberschrift: text('ueberschrift'), einleitung: text('einleitung'), knopf: text('knopf'), thema: text('thema') }),
    () => reload(),
  );
  const f = form.values;
  /** Address of the confirmation mail's text, for people who may change it. */
  const mailLink = $derived(d.confirm_mail && app.darf('newsletter.verwalten') ? href(`/reader-mails/${d.confirm_mail}`) : null);
</script>

<div class="grid gap-4">
  <section class="grid gap-4 rounded-xl border p-5" aria-labelledby="aendern">
    <div>
      <h2 id="aendern" class="text-base">Anmeldung</h2>
      <p class="m-0 text-sm text-muted-foreground [overflow-wrap:anywhere]">
        Anmeldeseite:
        {#if d.kunde.signup_page}<a class="underline underline-offset-2" href={d.kunde.anmeldeseite} target="_blank" rel="noopener">{d.kunde.anmeldeseite}</a>{:else}ausgeschaltet{/if}
      </p>
    </div>
    {#if d.eigene}
      <form class="grid gap-4" onsubmit={form.save} novalidate>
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
        <p class="m-0 text-xs text-muted-foreground">Ein leeres Feld nimmt die Vorgabe.</p>
        <Feld id="ueberschrift" titel="Überschrift">
          <Input id="ueberschrift" autocomplete="off" placeholder={d.texte.ueberschrift} bind:value={f.ueberschrift} />
        </Feld>
        <Feld id="einleitung" titel="Einleitung" hinweis="Bis 1.000 Zeichen. Zeilenumbrüche bleiben als Absätze erhalten.">
          <Textarea id="einleitung" rows={6} maxlength={1000} placeholder={d.texte.einleitung} bind:value={f.einleitung} />
        </Feld>
        <div class="grid gap-4 sm:grid-cols-2">
          <Feld id="knopf" titel="Knopf">
            <Input id="knopf" autocomplete="off" placeholder={d.texte.knopf} bind:value={f.knopf} />
          </Feld>
          <Feld id="thema" titel="Thema" hinweis={`Steht nicht auf der Anmeldeseite, sondern nach der Bestätigung (Seite und Willkommens-Mail): „… erhalten Sie unseren Newsletter mit ${f.thema.trim() || d.texte.thema || '…'}.“`}>
            <Input id="thema" autocomplete="off" placeholder={d.texte.thema} bind:value={f.thema} />
          </Feld>
        </div>
        <SaveBar {form} />
      </form>
    {:else}
      <dl class="m-0 grid gap-3 text-sm sm:grid-cols-[12rem_1fr] [&>dd]:m-0">
        <dt class="text-muted-foreground">Überschrift</dt><dd>{oderStrich(d.texte.ueberschrift)}</dd>
        <dt class="text-muted-foreground">Einleitung</dt><dd class="break-words whitespace-pre-line">{oderStrich(d.texte.einleitung)}</dd>
        <dt class="text-muted-foreground">Knopf</dt><dd>{oderStrich(d.texte.knopf)}</dd>
        <dt class="text-muted-foreground">Thema</dt><dd>{oderStrich(d.texte.thema)}</dd>
        <dt class="text-muted-foreground">Anmeldeseite</dt><dd>{d.kunde.signup_page ? 'An: Unter der Adresse oben kann man sich anmelden.' : 'Aus: Die Adresse zeigt nur „Diese Seite gibt es nicht“.'}</dd>
        <dt class="text-muted-foreground">Bestätigungs-Mail</dt><dd>{d.bestaetigungsmail ? 'An: Anmeldungen gelten erst nach dem Klick in der Mail.' : 'Aus: Anmeldungen gelten sofort, ohne Mail.'}{#if mailLink} <a class="underline underline-offset-2" href={mailLink}>Text der Mail ansehen</a>{/if}</dd>
      </dl>
    {/if}
  </section>

  <section class="grid gap-3 rounded-xl border p-5" aria-labelledby="website">
    <div>
      <h2 id="website" class="text-base">Anmeldung über die eigene Website</h2>
      <p class="m-0 text-sm text-muted-foreground">Nur nötig, wenn die Website die PHP-Bibliothek benutzt. Den Schlüssel dafür gibt es als Datei: unten unter „Adresse in E-Mails“, Weg „Über Ihre Website (SDK)“, Knopf „Schlüsseldatei erzeugen“.</p>
    </div>
    <p class="m-0 text-sm">{d.kunde.website ? 'Ein Schlüssel ist eingerichtet.' : 'Noch kein Schlüssel eingerichtet.'}</p>
    {#if d.kunde.website && d.eigene}
      <Button type="button" variant="outline" size="sm" class="min-h-9 justify-self-start" disabled={form.running} onclick={() => form.send({ website_schluessel: '' }, 'Die Anbindung der Website ist entfernt.', true)}>Anbindung entfernen</Button>
    {/if}
  </section>

  <!-- A box of its own: the card spans two columns where there are two. -->
  <div><LinkAddressCard value={d.link_address} editable={!!d.eigene} saved={reload} /></div>
</div>
