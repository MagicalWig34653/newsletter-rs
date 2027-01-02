<script lang="ts">
  import { onMount } from 'svelte';
  import { app, geheZu, mailfrage, nachfrage, sitzungLaden, teilpfad, verweiseAbfangen } from './api.svelte';
  import { bereichZu, sichtbar, viewsOf } from './navigation';
  import Anmelden from './Anmelden.svelte';
  import NoAccess from './NoAccess.svelte';
  import Einrichten from './Einrichten.svelte';
  import Adresse from './Adresse.svelte';
  import Bestaetigung from './Bestaetigung.svelte';
  import MailBestaetigung from './MailBestaetigung.svelte';
  import Shell from './Shell.svelte';
  import Laden from './Laden.svelte';
  import Ladefehler from './Ladefehler.svelte';
  import AuthRahmen from './AuthRahmen.svelte';
  import Uebersicht from './seiten/Uebersicht.svelte';
  import Empfaenger from './seiten/Empfaenger.svelte';
  import EmpfaengerEinzeln from './seiten/EmpfaengerEinzeln.svelte';
  import Tags from './seiten/Tags.svelte';
  import Forms from './seiten/Forms.svelte';
  import SignupMails from './seiten/SignupMails.svelte';
  import ReaderMessages from './seiten/ReaderMessages.svelte';
  import SignupMail from './seiten/SignupMail.svelte';
  import Entwuerfe from './seiten/Entwuerfe.svelte';
  import DraftEditor from './seiten/DraftEditor.svelte';
  import Templates from './seiten/Templates.svelte';
  import Versaende from './seiten/Versaende.svelte';
  import Versand from './seiten/Versand.svelte';
  import AuditLog from './seiten/AuditLog.svelte';
  import Media from './seiten/Media.svelte';
  import MediumDetail from './seiten/MediumDetail.svelte';
  import Import from './seiten/Import.svelte';
  import Personen from './seiten/Personen.svelte';
  import Person from './seiten/Person.svelte';
  import BotProtection from './seiten/BotProtection.svelte';
  import Einstellungen from './seiten/Einstellungen.svelte';
  import Mailserver from './seiten/Mailserver.svelte';
  import DomainsAndWebsite from './seiten/DomainsAndWebsite.svelte';
  import Senders from './seiten/Senders.svelte';
  import SenderDetail from './seiten/SenderDetail.svelte';
  import Konto from './seiten/Konto.svelte';
  import Newsletters from './seiten/Newsletters.svelte';
  import ServerSeite from './seiten/Server.svelte';
  import Hinweisseite from './seiten/Hinweisseite.svelte';

  onMount(sitzungLaden);

  const teil = $derived(teilpfad());
  const bereich = $derived(bereichZu(teil));
  const teile = $derived(teil.split('/').filter(Boolean));
  const titel = $derived(teil === '/account' ? 'Mein Konto' : (bereich?.titel ?? 'Nicht gefunden'));
  const erlaubt = $derived(!bereich || sichtbar(bereich, (r) => app.darf(r)));
</script>

<svelte:document onclick={verweiseAbfangen} />

{#if teil === '/setup'}
  <Einrichten />
{:else if teil === '/address'}
  <Adresse />
{:else if !app.geladen}
  <main class="mx-auto min-h-screen w-full max-w-3xl p-4 sm:p-8"><Laden /></main>
{:else if !app.sitzung && app.ausfall}
  <AuthRahmen>
    <h1>Gerade nicht erreichbar</h1>
    <div class="meldung">
      <Ladefehler
        text={app.ausfall}
        erneut={() => {
          app.geladen = false;
          void sitzungLaden();
        }}
      />
    </div>
  </AuthRahmen>
{:else if !app.sitzung}
  <Anmelden />
{:else if !app.sitzung.mandant}
  <NoAccess />
{:else}
  <Shell {titel}>
    <!-- The settings and „Personen & Rechte“ keep their page while the view changes; only the content is swapped. -->
    {#key viewsOf(teil) ?? app.pfad}
      {#if teil === '/account'}
        <Konto />
      {:else if !bereich}
        <Hinweisseite titel="Seite nicht gefunden" text="Diese Adresse gibt es in der Verwaltung nicht." />
      {:else if !erlaubt}
        <Hinweisseite
          titel="Nicht freigegeben"
          text="Für diese Seite fehlt Ihnen die Berechtigung. Fragen Sie eine Person mit Zugang zu „Personen & Rechte“, ob sie Ihnen eine passende Rolle gibt."
        />
      {:else if bereich.id === 'uebersicht'}
        <Uebersicht />
      {:else if bereich.id === 'empfaenger'}
        {#if teile[1]}<EmpfaengerEinzeln id={teile[1]} />{:else}<Empfaenger />{/if}
      {:else if bereich.id === 'tags'}
        <Tags />
      {:else if bereich.id === 'forms'}
        <Forms />
      {:else if bereich.id === 'signup-mails'}
        {#if teile[1] === 'messages'}<ReaderMessages />{:else if teile[1]}<SignupMail mailKey={teile[1]} />{:else}<SignupMails />{/if}
      {:else if bereich.id === 'entwuerfe'}
        {#if teile[1]}<DraftEditor id={teile[1]} />{:else}<Entwuerfe />{/if}
      {:else if bereich.id === 'vorlagen'}
        <Templates />
      {:else if bereich.id === 'versaende'}
        {#if teile[2] === 'edit'}<DraftEditor id={teile[1]} resume />{:else if teile[1]}<Versand id={teile[1]} />{:else}<Versaende />{/if}
      {:else if bereich.id === 'media'}
        {#if teile[1]}<MediumDetail id={teile[1]} />{:else}<Media />{/if}
      {:else if bereich.id === 'import'}
        <Import />
      {:else if bereich.id === 'personen'}
        {#if teile[1] === 'person' && teile[2]}<Person id={teile[2]} />{:else}<Personen reiter={teile[1] ?? ''} />{/if}
      {:else if bereich.id === 'protokoll'}
        <AuditLog />
      {:else if bereich.id === 'mailserver'}
        <Mailserver />
      {:else if bereich.id === 'senders'}
        {#if teile[1]}<SenderDetail id={teile[1]} />{:else}<Senders />{/if}
      {:else if bereich.id === 'domains'}
        <DomainsAndWebsite />
      {:else if bereich.id === 'newsletter'}
        <Newsletters />
      {:else if bereich.id === 'server'}
        <ServerSeite />
      {:else if bereich.id === 'bot-protection'}
        <BotProtection />
      {:else if bereich.id === 'einstellungen'}
        <Einstellungen />
      {/if}
    {/key}
  </Shell>
{/if}

<!-- Mounted only when needed: that way the question lies above an already open dialog. -->
{#if nachfrage.text !== null}<Bestaetigung />{/if}
{#if mailfrage.angaben !== null}<MailBestaetigung />{/if}
