<script lang="ts">
  import { onMount } from 'svelte';
  import { Switch } from 'bits-ui';
  import { Plus } from '@lucide/svelte';
  import { Button } from '$lib/components/ui/button';
  import { Input } from '$lib/components/ui/input';
  import { Textarea } from '$lib/components/ui/textarea';
  import * as Dialog from '$lib/components/ui/dialog';
  import { adminRequest as request, hasPermission, href } from '../api.svelte';
  import PageHeader from '../Kopf.svelte';
  import ObjectHistory from '../ObjectHistory.svelte';
  import Field from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import MailSwitch from '../MailSchalter.svelte';
  import Alert from '../Meldung.svelte';
  import StatusLabel from '../StatusLabel.svelte';
  import FormTemplateEditor from '../FormTemplateEditor.svelte';

  type Integration = 'domain' | 'php';
  type AddressMode = 'default' | 'subdomain' | 'website';
  /** The customer's default address (Einstellungen), as the forms page needs it for the first choice. */
  type CustomerAddress = {
    mode: 'system' | 'subdomain' | 'website';
    host: string | null;
    website_url: string | null;
    system_url: string;
    website_key: boolean;
    /** The newsletter's privacy address: applies to every form without its own. */
    privacy_url: string | null;
  };
  type Step = 'create' | 'edit' | 'delete' | 'code' | 'test' | 'publish';
  type Protection = 'none' | 'torwache' | 'turnstile';
  type Way = {
    id: number;
    name: string;
    tag_id: number | null;
    tag_name: string | null;
    integration: Integration;
    bot_protection: Protection;
    turnstile_site_key: string | null;
    turnstile_secret_set: boolean;
    confirmation_mail: boolean;
    snippet: string;
    install_instructions: string;
    status: 'test' | 'published';
    test_email: string | null;
    tested: boolean;
    /** Own address for the confirmation link; null: the customer's address (Einstellungen). */
    link_host: string | null;
    /** Own page on the website (SDK) for the confirmation link; null: see link_host. */
    link_page: string | null;
    /** The form's own privacy address (https or #anchor); null: the newsletter's. */
    privacy_url: string | null;
    /** Where the privacy link of the embed code leads; null: the code has none. */
    privacy_link: string | null;
    /** `system`: the website asks for the fields; `website`: they stand in its page. */
    field_source: FieldSource;
    heading: string | null;
    /** As they stand now, also where nothing is entered. */
    button_label: string;
    consent_text: string;
    /** It uses its own HTML instead of the newsletter's template. */
    own_template: boolean;
    /** When the website asked for the fields for the first time. */
    embed_seen_at: string | null;
  };
  type FieldSource = 'system' | 'website';
  type Tag = { id: number; name: string };

  let ways = $state<Way[] | null>(null);
  let tags = $state<Tag[]>([]);
  let customerAddress = $state<CustomerAddress | null>(null);
  let loadError = $state(false);
  let notice = $state('');
  const canEdit = $derived(hasPermission('newsletter.verwalten'));
  const canSetAddress = $derived(hasPermission('kunde.verwalten'));
  const canEditHtml = $derived(hasPermission('forms.edit_html'));
  /** The HTML of PHP forms stands in the PHP page of the website. */
  const hasTemplate = $derived(!!ways && (!ways.length || ways.some((w) => w.integration === 'domain')));
  /** Where the fields of a form stand, and whose HTML they have. */
  const htmlState = (way: Way) => {
    if (way.integration === 'php') return '';
    if (way.field_source === 'website') return 'Felder auf der Website';
    const look = way.own_template ? 'Eigene Vorlage' : 'Nutzt die Vorlage';
    return `${look} · ${way.embed_seen_at ? 'Neuer Code eingebaut' : 'Neuer Code noch nicht auf der Website'}`;
  };
  let editor = $state<{ target: 'newsletter' | number; name: string } | null>(null);
  async function htmlChanged() {
    await load();
    // The open form dialog keeps what was typed; only what it knows about the form is renewed.
    if (open && selected) {
      const fresh = ways?.find((w) => w.id === selected!.id);
      if (fresh) {
        if (selected.own_template !== fresh.own_template) appearance = fresh.own_template ? 'own' : 'template';
        selected = fresh;
      }
    }
  }
  const integrationLabel = (value: Integration) => value === 'php' ? 'PHP-Bibliothek' : 'HTML-Code';
  const modeOf = (way: Way | null): AddressMode => way?.link_page ? 'website' : way?.link_host ? 'subdomain' : 'default';
  const bare = (url: string) => url.replace(/^https?:\/\//, '');
  /** Address and way of the customer's default, e.g. "news.ihre-praxis.de, Eigene Domain (DNS)". */
  const defaultAddress = $derived.by(() => {
    const a = customerAddress;
    if (a?.mode === 'subdomain' && a.host) return `${a.host}, Eigene Domain (DNS)`;
    if (a?.mode === 'website' && a.website_url) return `${bare(a.website_url)}, Über Ihre Website`;
    return a ? `${bare(a.system_url)}, Adresse des Newsletter-Systems` : '';
  });

  async function load() {
    loadError = false;
    // The protection belongs to the same load: "Neues Formular" must not show before its preselection is known.
    const [formsResult, tagsResult, addressResult, protectionResult] = await Promise.all([
      request<Way[]>('GET', 'ways'),
      request<Tag[]>('GET', 'tags'),
      request<CustomerAddress>('GET', 'link-address'),
      hasPermission('einstellungen.lesen') ? request<{ enabled: boolean; forms: boolean }>('GET', 'signup-protection') : null,
    ]);
    if (protectionResult?.status === 200 && protectionResult.data.enabled && protectionResult.data.forms) protectionDefault = 'torwache';
    if (formsResult.status === 200 && tagsResult.status === 200 && addressResult.status === 200) {
      ways = formsResult.data;
      tags = tagsResult.data;
      customerAddress = addressResult.data;
      return true;
    }
    loadError = true;
    return false;
  }
  onMount(async () => {
    await load();
    // "Ändern" on the page "Schutz vor Bots" leads straight to the form.
    const wanted = ways?.find((w) => w.id === Number(new URLSearchParams(location.search).get('protection')));
    if (wanted && hasPermission('newsletter.verwalten')) show(wanted, 'edit');
  });

  let open = $state(false);
  let step = $state<Step>('create');
  let selected = $state<Way | null>(null);
  let name = $state('');
  let tagId = $state(0);
  let integration = $state<Integration>('domain');
  let confirmationMail = $state(true);
  let protection = $state<Protection>('none');
  // What a new form gets: the built-in check once the newsletter protects its website.
  let protectionDefault: Protection = 'none';
  // New forms go live for everyone at once; the test stays a voluntary step.
  let publishNow = $state(true);
  let siteKey = $state('');
  // Never filled from the server: empty means "keep the saved one".
  let secretKey = $state('');
  let email = $state('');
  let addressMode = $state<AddressMode>('default');
  let linkHost = $state('');
  let linkPage = $state('');
  let privacyUrl = $state('');
  let fieldSource = $state<FieldSource>('system');
  let appearance = $state<'template' | 'own'>('template');
  let heading = $state('');
  let buttonLabel = $state('');
  let consentText = $state('');
  let fieldErrors = $state<Record<string, string>>({});
  let dialogError = $state('');
  let busy = $state(false);
  let copied = $state(false);

  const choices = $derived([
    { value: 'none', label: 'Kein Bot-Schutz', hint: confirmationMail ? 'Nur die Bestätigungs-Mail schützt vor fremden Adressen.' : 'Ohne Bestätigungs-Mail braucht das Formular einen Schutz.', off: !confirmationMail },
    { value: 'torwache', label: 'Torwache', hint: 'Eigener Schutz: Der Browser löst kurz eine Aufgabe. Keine Daten an Dritte.', off: false },
    { value: 'turnstile', label: 'Cloudflare Turnstile', hint: !confirmationMail && integration === 'domain' ? 'Nicht möglich bei HTML-Code ohne Bestätigungs-Mail.' : 'Cloudflare prüft, ob ein Mensch ausfüllt. Site Key und Secret Key nötig.', off: !confirmationMail && integration === 'domain' },
  ] satisfies { value: Protection; label: string; hint: string; off: boolean }[]);

  // A choice that is not possible (any more) never stays selected.
  $effect(() => {
    if (choices.find((choice) => choice.value === protection)?.off) protection = 'torwache';
  });

  function show(way: Way | null, next: Step) {
    selected = way;
    step = next;
    name = way?.name ?? '';
    tagId = way ? (way.tag_id ?? 0) : 0;
    integration = way?.integration ?? 'domain';
    confirmationMail = way?.confirmation_mail ?? true;
    protection = way?.bot_protection ?? protectionDefault;
    publishNow = true;
    siteKey = way?.turnstile_site_key ?? '';
    secretKey = '';
    email = way?.test_email ?? '';
    addressMode = modeOf(way);
    linkHost = way?.link_host ?? '';
    linkPage = way?.link_page ?? '';
    privacyUrl = way?.privacy_url ?? '';
    fieldSource = way?.field_source ?? 'system';
    appearance = way?.own_template ? 'own' : 'template';
    heading = way?.heading ?? '';
    buttonLabel = way?.button_label ?? '';
    consentText = way?.consent_text ?? '';
    fieldErrors = {};
    dialogError = '';
    copied = false;
    open = true;
  }

  async function submit(path: string, payload?: unknown, afterSave?: (id: number) => Promise<Problem>, toTemplate = false) {
    busy = true;
    fieldErrors = {};
    dialogError = '';
    const operation = step;
    const current = selected;
    const response = await request<{ field?: string; id?: number }>('POST', path, payload);
    if (response.cancelled) {
      busy = false;
      return;
    }
    if (response.status !== 200) {
      const field = response.data?.field;
      if (field) fieldErrors = { [field]: response.error ?? '' };
      if (!field || (operation === 'test' && field !== 'email')) {
        dialogError = response.error ?? 'Bitte versuchen Sie es noch einmal.';
      }
      busy = false;
      return;
    }

    // A new form gets its own address right after it exists; if that fails the form stays and the dialog says why.
    const addressProblem = afterSave && response.data.id ? await afterSave(response.data.id) : null;
    // Only once the form is stored: a refused field must not have changed the website already.
    const lookKept = toTemplate && !(await useNewsletterTemplate(current!.id));
    const loaded = await load();
    busy = false;
    if (!loaded) {
      open = false;
      return;
    }
    const updated = ways?.find((way) => way.id === (response.data.id ?? current?.id));
    if (lookKept && updated) {
      const why = dialogError;
      show(updated, 'edit');
      appearance = 'template';
      dialogError = `Das Formular ist gespeichert. ${why}`;
      return;
    }
    if (addressProblem && updated) {
      const entered = { addressMode, linkHost, linkPage };
      show(updated, 'edit');
      ({ addressMode, linkHost, linkPage } = entered);
      fieldErrors = addressProblem === 'cancelled' ? {} : { [addressProblem.field]: addressProblem.text };
      dialogError = addressProblem === 'cancelled'
        ? 'Das Formular wurde angelegt. Die Adresse wurde nicht übernommen, weil Sie nicht bestätigt haben.'
        : 'Das Formular wurde angelegt, aber die Adresse für die Bestätigungen nicht übernommen.';
      return;
    }
    if (operation === 'create' && updated) show(updated, 'code');
    else if (operation === 'test' && updated?.status === 'test') show(updated, 'test');
    else {
      open = false;
      // The embed code on the website is a copy: a new privacy address shows there only once the code is set again.
      if (operation === 'edit' && updated && updated.field_source === 'website' && updated.privacy_link !== current?.privacy_link) notice = `„${updated.name}“ gespeichert. Setzen Sie den Code neu auf Ihrer Website ein, damit dort der neue Datenschutz-Link steht.`;
      if (updated?.status === 'published' && (operation === 'test' || operation === 'publish')) notice = `„${updated.name}“ ist für alle frei.`;
    }
  }

  const addressChanged = () => {
    const current = modeOf(selected);
    return addressMode !== current
      || (addressMode === 'subdomain' && linkHost.trim() !== (selected?.link_host ?? ''))
      || (addressMode === 'website' && linkPage.trim() !== (selected?.link_page ?? ''));
  };

  /** Why an address was not saved; `field` names the input it belongs to. `cancelled`: the passkey step was left. */
  type Problem = { field: string; text: string } | 'cancelled' | null;

  async function saveAddress(id: number): Promise<Problem> {
    const r = await request<{ field?: string }>('POST', `ways/${id}/link-address`, { mode: addressMode, host: linkHost.trim(), url: linkPage.trim() });
    if (r.cancelled) return 'cancelled';
    if (r.status === 200) return null;
    return { field: r.data?.field ?? 'link_address', text: r.error ?? 'Bitte versuchen Sie es noch einmal.' };
  }

  /** The fields about the HTML. A text is sent only when it was changed: what stands there may be the program's own. */
  function htmlFields() {
    if (integration === 'php') return {};
    const changed = (value: string, before: string) => (value.trim() === before ? undefined : value.trim());
    return {
      field_source: fieldSource,
      heading: changed(heading, selected?.heading ?? ''),
      button_label: changed(buttonLabel, selected?.button_label ?? ''),
      consent_text: changed(consentText, selected?.consent_text ?? ''),
    };
  }

  /** Choosing the newsletter's template again for a form with its own HTML, asked for with the passkey. */
  async function useNewsletterTemplate(id: number) {
    // The server takes the step only for the state it was asked about.
    const state = await request<{ revision: string }>('GET', `form-templates/${id}`);
    if (state.status !== 200) {
      dialogError = state.error ?? 'Bitte versuchen Sie es noch einmal.';
      return false;
    }
    const r = await request<{ conflict?: boolean }>('POST', `form-templates/${id}/use-newsletter`, { revision: state.data.revision });
    if (r.status === 200) return true;
    dialogError = r.cancelled || r.status === 403 ? 'Das Aussehen wurde nicht geändert, weil Sie nicht bestätigt haben.' : (r.error ?? 'Bitte versuchen Sie es noch einmal.');
    return false;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const turnstile = protection === 'turnstile';
    const payload = {
      name: name.trim(), tag_id: tagId || null, integration, confirmation_mail: confirmationMail,
      bot_protection: protection, turnstile_site_key: siteKey.trim() || null,
      turnstile_secret_key: turnstile ? secretKey.trim() || null : null,
      privacy_url: privacyUrl.trim(),
      ...(step === 'create' ? { publish: publishNow } : {}),
      ...htmlFields(),
    };
    const withAddress = canSetAddress && confirmationMail;
    if (step === 'create') {
      const wanted = withAddress && addressMode !== 'default';
      void submit('ways', payload, wanted ? saveAddress : undefined);
      return;
    }
    // Edit: the address is checked before anything else is saved.
    if (selected && withAddress && addressChanged()) {
      busy = true;
      fieldErrors = {};
      dialogError = '';
      const problem = await saveAddress(selected.id);
      busy = false;
      if (problem === 'cancelled') return;
      if (problem) {
        fieldErrors = { [problem.field]: problem.text };
        return;
      }
    }
    const toTemplate = !!selected?.own_template && appearance === 'template' && integration !== 'php' && fieldSource === 'system';
    void submit(`ways/${selected!.id}`, payload, undefined, toTemplate);
  }

  async function checkTest() {
    const id = selected?.id;
    busy = true;
    dialogError = '';
    const loaded = await load();
    busy = false;
    const updated = loaded ? ways?.find((way) => way.id === id) : undefined;
    if (!updated) {
      dialogError = 'Der Teststand konnte nicht geladen werden. Bitte prüfen Sie ihn noch einmal.';
      return;
    }
    if (updated.status === 'published') {
      open = false;
      notice = `„${updated.name}“ ist für alle frei.`;
      return;
    }
    show(updated, 'test');
    if (!updated.tested) dialogError = 'Der Testeintrag fehlt noch. Tragen Sie die Testadresse auf Ihrer Website ein und bestätigen Sie die Mail, falls eine ankommt.';
  }

  async function copy() {
    if (!selected) return;
    try {
      await navigator.clipboard.writeText(selected.snippet);
      copied = true;
    } catch {
      const code = document.querySelector<HTMLTextAreaElement>('#form-code');
      code?.focus();
      code?.select();
    }
  }

  const sources: { value: FieldSource; label: string; hint: string }[] = [
    { value: 'system', label: 'Felder aus dem Newslettersystem (empfohlen)', hint: 'Die Website bekommt nur zwei Zeilen. Änderungen erscheinen sofort.' },
    { value: 'website', label: 'Felder auf der Website', hint: 'Wie heute: Sie setzen den ganzen Code ein, und nach jeder Änderung neu.' },
  ];

  const addressHints: Record<AddressMode, string> = {
    default: 'Der Link in der Bestätigungs-Mail führt zur Adresse, die Sie in den Einstellungen gewählt haben. Abmeldelinks laufen immer über diese Adresse.',
    subdomain: 'Nur der Link in der Bestätigungs-Mail dieses Formulars führt auf eine eigene Adresse. Abmeldelinks laufen weiter über den Standard des Newsletters.',
    website: 'Nur der Link in der Bestätigungs-Mail dieses Formulars führt auf eine Seite Ihrer Website. Abmeldelinks laufen weiter über den Standard des Newsletters.',
  };
</script>

<PageHeader title="Formulare" description="Richten Sie Formulare für Ihre Website ein. Sie können den Eintrag vor dem Freischalten testen, nötig ist das nicht.">
  {#snippet actions()}
    {#if canEdit && ways?.length}
      <Button onclick={() => show(null, 'create')}><Plus size={16} aria-hidden="true" />Neues Formular</Button>
    {/if}
  {/snippet}
</PageHeader>

{#if ways && !canEdit}<p class="text-sm text-muted-foreground">Sie dürfen Formulare ansehen, aber nicht ändern.</p>{/if}
{#if notice}<p class="text-sm font-medium" role="status">{notice}</p>{/if}
{#snippet assign(way: Way, ondone: () => unknown)}
  <Assign type="form" ids={[way.id]} what={`Formular „${way.name}“`} ariaLabel={`Formular „${way.name}“ einem anderen Newsletter zuweisen`} {ondone} />
{/snippet}

<div class="page-scroll">
  {#if hasTemplate && !loadError}
    <section class="content-enter mb-2 flex flex-col gap-3 rounded-xl border p-4 sm:flex-row sm:items-center sm:justify-between" aria-labelledby="form-template-card" data-testid="form-template-card">
      <div class="min-w-0">
        <h2 id="form-template-card" class="m-0 text-sm font-medium">HTML-Vorlage für alle Formulare</h2>
        <p class="mt-1 mb-0 text-sm text-muted-foreground">Einmal gestalten, gilt für jedes Formular dieses Newsletters. Ein Formular kann eine eigene Vorlage bekommen.</p>
      </div>
      <Button variant="outline" class="min-h-11 shrink-0 self-start sm:min-h-9 sm:self-auto" onclick={() => (editor = { target: 'newsletter', name: '' })}>{canEditHtml ? 'Vorlage bearbeiten' : 'Vorlage ansehen'}</Button>
    </section>
  {/if}
  {#if loadError}
    <LoadError message="Die Formulare konnten nicht geladen werden." retry={load} />
  {:else if !ways}
    <Loading rows={2} />
  {:else if ways.length === 0}
    <div class="content-enter rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0 font-medium text-foreground">Noch keine Formulare.</p>
      {#if canEdit}
        <p class="mt-1 mb-0">Legen Sie eines an, zum Beispiel „Shop-Eröffnung“. Danach bekommen Sie den Code für Ihre Website.</p>
        <Button class="mt-3" onclick={() => show(null, 'create')}><Plus size={16} aria-hidden="true" />Neues Formular</Button>
      {/if}
    </div>
  {:else}
    <ul class="content-enter m-0 flex list-none flex-col gap-2 p-0">
      {#each ways as way (way.id)}
        <li class="list-row flex flex-col gap-3 rounded-xl border p-4 xl:flex-row xl:items-center xl:justify-between">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span class="font-medium [overflow-wrap:anywhere]">{way.name}</span>
              <StatusLabel status={way.status === 'test' ? 'unchecked' : 'ok'} word={way.status === 'test' ? 'Test' : 'Für alle frei'} class="text-[13px] font-medium" />
            </div>
            <span class="mt-1 block text-sm text-muted-foreground">
              {integrationLabel(way.integration)} · {#if way.tag_id}Meldet zum Newsletter an und setzt den Tag <a class="underline underline-offset-2" href={href(`/recipients?tag=${way.tag_id}`)}>„{way.tag_name}“</a>{:else}Meldet zum Newsletter an, ohne Tag{/if}
              · {way.confirmation_mail ? 'mit Bestätigungs-Mail' : 'ohne Bestätigungs-Mail'}{way.bot_protection === 'torwache' ? ' · Torwache' : way.bot_protection === 'turnstile' ? ' · Cloudflare Turnstile' : ' · ohne Bot-Schutz'}{way.link_page ? ` · Bestätigung: Über Ihre Website, ${bare(way.link_page)}` : way.link_host ? ` · Bestätigung: Eigene Domain (DNS), ${way.link_host}` : ''}{way.privacy_link ? '' : ' · ohne Datenschutz-Link'}
            </span>
            {#if htmlState(way)}<span class="mt-1 block text-sm" data-testid="form-html-state">{htmlState(way)}</span>{/if}
          </div>
          <div class="flex shrink-0 flex-wrap gap-2">
            {#if way.status === 'test' && canEdit}
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`Einbau und Test für „${way.name}“`} onclick={() => show(way, way.test_email ? 'test' : 'code')}>Einbau und Test</Button>
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`„${way.name}“ freischalten`} onclick={() => show(way, 'publish')}>Freischalten</Button>
            {:else}
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`Code für „${way.name}“ anzeigen`} onclick={() => show(way, 'code')}>Code anzeigen</Button>
            {/if}
            {#if canEdit}
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`„${way.name}“ bearbeiten`} onclick={() => show(way, 'edit')}>Bearbeiten</Button>
            {/if}
            <!-- Whoever may edit the form reaches its HTML in „Bearbeiten“; for everyone else it is here. -->
            {#if !canEdit && way.integration === 'domain' && (canEditHtml || way.own_template)}
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`Eigenes HTML für „${way.name}“ ${canEditHtml ? 'bearbeiten' : 'ansehen'}`} onclick={() => (editor = { target: way.id, name: way.name })}>Eigenes HTML {canEditHtml ? 'bearbeiten' : 'ansehen'}</Button>
            {/if}
            <div class="contents max-sm:hidden">{@render assign(way, load)}</div>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl">
    {#if step === 'code' && selected}
      {@const [steps, technical] = selected.install_instructions.split('\n\nFür die Webentwicklung:\n')}
      <Dialog.Header>
        <Dialog.Title>Code für „{selected.name}“</Dialog.Title>
        <Dialog.Description class="whitespace-pre-line">{steps}</Dialog.Description>
      </Dialog.Header>
      {#if !selected.privacy_link}
        <Alert art="warnung">{selected.field_source === 'system' ? 'Dieses Formular hat keinen Datenschutz-Link. Tragen Sie beim Formular (Bearbeiten) oder in den Einstellungen eine Datenschutz-Adresse ein.' : 'Dieser Code hat keinen Datenschutz-Link. Tragen Sie beim Formular (Bearbeiten) oder in den Einstellungen eine Datenschutz-Adresse ein und setzen Sie den Code danach neu ein.'}</Alert>
      {/if}
      <div class="grid gap-2">
        <Button class="justify-self-start" variant="outline" onclick={copy}>{copied ? 'Kopiert' : 'Code kopieren'}</Button>
        <Textarea id="form-code" class="h-52 font-mono text-xs [field-sizing:fixed]" readonly value={selected.snippet} aria-label="Code für die Website" />
      </div>
      {#if selected.field_source === 'system'}
        <p class="m-0 text-xs text-muted-foreground">Der Platz für das Formular ist reserviert, die Seite springt nicht. Ohne JavaScript oder ohne Verbindung zum Newslettersystem steht dort ein Hinweis. Bereits eingebaute alte Codes funktionieren weiter.</p>
      {/if}
      {#if technical}<details class="text-sm text-muted-foreground">
        <summary class="cursor-pointer font-medium">Für die Webentwicklung</summary>
        <p class="m-0 whitespace-pre-line break-words">{technical}</p>
      </details>{/if}
      {#if canEdit && selected.status === 'test'}
        <Dialog.Footer class="sticky -bottom-4 z-10 bg-popover shadow-[0_-8px_12px_-8px_rgb(0_0_0/0.15)]">
          <Button onclick={() => show(selected, 'test')}>Test vorbereiten</Button>
        </Dialog.Footer>
      {/if}
    {:else if step === 'test' && selected}
      <Dialog.Header>
        <Dialog.Title>Test für „{selected.name}“</Dialog.Title>
        <Dialog.Description>Bis zur Freischaltung nimmt das Formular nur die Testadresse an. Der Test läuft wie im späteren Betrieb.</Dialog.Description>
      </Dialog.Header>
      {#if selected.tested}
        <p class="text-sm" role="status">Der Testeintrag war erfolgreich. Nach dem Freischalten können sich alle auf Ihrer Website eintragen.</p>
      {:else}
        <form class="grid gap-3" onsubmit={(event) => {
          event.preventDefault();
          void submit(`ways/${selected!.id}/test`, { email: email.trim() });
        }}>
          <Field id="form-test-email" label="Testadresse" hint="Nutzen Sie eine eigene Adresse, mit der Sie sich {selected.tag_id ? 'für diesen Tag' : 'für den Newsletter'} noch nicht eingetragen haben." error={fieldErrors.email}>
            <Input id="form-test-email" type="email" required maxlength={254} bind:value={email} aria-invalid={fieldErrors.email ? 'true' : undefined} aria-describedby={fieldErrors.email ? 'form-test-email-hinweis form-test-email-fehler' : 'form-test-email-hinweis'} />
          </Field>
          {#if !selected.test_email || email.trim().toLowerCase() !== selected.test_email}
            <Button type="submit" class="justify-self-start" disabled={busy || !email.trim()}>Testadresse festlegen</Button>
          {/if}
        </form>
        {#if selected.test_email}
          <p class="m-0 text-sm">Tragen Sie <strong class="[overflow-wrap:anywhere]">{selected.test_email}</strong> auf Ihrer Website ein. {selected.confirmation_mail ? 'Öffnen Sie danach die Bestätigungs-Mail und bestätigen Sie den Eintrag.' : 'Prüfen Sie danach die Bestätigung auf Ihrer Website.'}</p>
        {/if}
      {/if}
      {#if dialogError}<Alert>{dialogError}</Alert>{/if}
      <Dialog.Footer>
        <Button variant="outline" disabled={busy} onclick={() => show(selected, 'code')}>Code anzeigen</Button>
        {#if selected.tested}
          <Button disabled={busy} onclick={() => submit(`ways/${selected!.id}/publish`)}>Für alle freischalten</Button>
        {:else if selected.test_email}
          <Button disabled={busy} onclick={checkTest}>{busy ? 'Wird geprüft …' : 'Test prüfen'}</Button>
        {/if}
      </Dialog.Footer>
    {:else if step === 'publish' && selected}
      <Dialog.Header>
        <Dialog.Title>„{selected.name}“ freischalten?</Dialog.Title>
        <Dialog.Description>
          {selected.tested ? 'Der Testeintrag war erfolgreich. ' : 'Sie haben dieses Formular noch nicht getestet. '}Nach dem Freischalten kann sich jeder über das Formular eintragen, überall, wo der Code eingebaut ist.
        </Dialog.Description>
      </Dialog.Header>
      {#if dialogError}<Alert>{dialogError}</Alert>{/if}
      <Dialog.Footer>
        <Button variant="outline" disabled={busy} onclick={() => show(selected, selected!.test_email ? 'test' : 'code')}>{selected.tested ? 'Zurück' : 'Erst testen'}</Button>
        <Button disabled={busy} onclick={() => submit(`ways/${selected!.id}/publish`)}>{busy ? 'Wird freigeschaltet …' : 'Freischalten'}</Button>
      </Dialog.Footer>
    {:else if step === 'delete' && selected}
      <Dialog.Header>
        <Dialog.Title>Formular „{selected.name}“ löschen?</Dialog.Title>
        <Dialog.Description>Wo der Code eingebaut ist, kann sich danach niemand mehr eintragen. {selected.tag_id ? `Der Tag „${selected.tag_name}“ und alle Einträge bleiben.` : 'Alle Einträge bleiben.'}</Dialog.Description>
      </Dialog.Header>
      {#if dialogError}<Alert>{dialogError}</Alert>{/if}
      <Dialog.Footer>
        <Button variant="outline" onclick={() => show(selected, 'edit')}>Abbrechen</Button>
        <Button variant="destructive" disabled={busy} onclick={() => submit(`ways/${selected!.id}/delete`)}>{busy ? 'Wird gelöscht …' : 'Löschen'}</Button>
      </Dialog.Footer>
    {:else}
      <form onsubmit={save} novalidate class="grid grid-cols-1 gap-4">
        <Dialog.Header>
          <Dialog.Title>{step === 'create' ? 'Neues Formular' : 'Formular bearbeiten'}</Dialog.Title>
        </Dialog.Header>
        {#if step !== 'create' && selected}<p class="m-0 text-sm"><ObjectHistory type="form" id={selected.id} back="/forms" backLabel="zu den Formularen" /></p>{/if}
        <Field id="form-name" label="Name" hint="Nur für Sie. Er erscheint als Herkunft beim Eintrag." error={fieldErrors.name}>
          <Input id="form-name" class="h-10" maxlength={100} autocomplete="off" required bind:value={name} aria-invalid={fieldErrors.name ? 'true' : undefined} aria-describedby={fieldErrors.name ? 'form-name-hinweis form-name-fehler' : 'form-name-hinweis'} />
        </Field>
        {#if canSetAddress && confirmationMail}
          <Field id="form-address" label="Adresse für Bestätigungen" hint={addressMode === 'default' && defaultAddress ? `Zurzeit: ${defaultAddress}. ${addressHints.default}` : addressHints[addressMode]} error={fieldErrors.link_address}>
            <select id="form-address" class="field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={addressMode} aria-describedby={fieldErrors.link_address ? 'form-address-hinweis form-address-fehler' : 'form-address-hinweis'}>
              <option value="default">Standard des Newsletters{defaultAddress ? ` (${defaultAddress})` : ''}</option>
              <option value="subdomain">Eigene Domain (DNS)</option>
              <option value="website">Über Ihre Website</option>
            </select>
          </Field>
          {#if addressMode === 'subdomain'}
            <Field id="form-link-host" label="Eigene Domain" hint="Zum Beispiel anmeldung.ihre-praxis.de. Sie muss per DNS auf das Newsletter-System zeigen und wird beim Speichern geprüft." error={fieldErrors.link_host}>
              <Input id="form-link-host" class="h-10" maxlength={253} autocomplete="off" spellcheck={false} placeholder="anmeldung.ihre-praxis.de" bind:value={linkHost} aria-invalid={fieldErrors.link_host ? 'true' : undefined} aria-describedby={fieldErrors.link_host ? 'form-link-host-hinweis form-link-host-fehler' : 'form-link-host-hinweis'} />
            </Field>
          {:else if addressMode === 'website'}
            <Field id="form-link-page" label="Seite auf Ihrer Website" hint="Die Seite mit der PHP-Bibliothek, zum Beispiel www.ihre-praxis.de/newsletter.php. Sie wird beim Speichern geprüft und braucht den Schlüssel der Website aus den Einstellungen." error={fieldErrors.link_page}>
              <Input id="form-link-page" class="h-10" maxlength={300} autocomplete="off" spellcheck={false} placeholder="https://www.ihre-praxis.de/newsletter.php" bind:value={linkPage} aria-invalid={fieldErrors.link_page ? 'true' : undefined} aria-describedby={fieldErrors.link_page ? 'form-link-page-hinweis form-link-page-fehler' : 'form-link-page-hinweis'} />
            </Field>
          {/if}
        {/if}
        {#if step === 'create'}
          <Field id="form-integration" label="Einbau auf Ihrer Website" hint={integration === 'php' ? 'Ihr Website-Server nimmt den Eintrag entgegen und gibt ihn über die PHP-Bibliothek weiter. Sie bekommen den PHP-Code und eine Anleitung dazu.' : 'Sie fügen den fertigen HTML-Code direkt in eine Seite Ihrer Website ein. Sie brauchen dafür keinen eigenen Server-Code.'}>
            <select id="form-integration" class="field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={integration} aria-describedby="form-integration-hinweis">
              <option value="domain">HTML-Code einfügen</option>
              <option value="php">PHP-Bibliothek</option>
            </select>
          </Field>
        {/if}
        <Field id="form-tag" label="Tag" hint={tagId ? 'Wer sich einträgt, wird zum Newsletter angemeldet und bekommt diesen Tag.' : 'Wer sich einträgt, wird zum Newsletter angemeldet und bekommt keinen Tag.'} error={fieldErrors.tag_id}>
          <select id="form-tag" class="field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={tagId} aria-describedby={fieldErrors.tag_id ? 'form-tag-hinweis form-tag-fehler' : 'form-tag-hinweis'}>
            <option value={0}>Kein Tag – nur zum Newsletter anmelden</option>
            {#each tags as tag (tag.id)}<option value={tag.id}>{tag.name}</option>{/each}
          </select>
        </Field>
        <Field id="form-privacy" label="Datenschutz-Adresse" hint={`Freiwillig. ${customerAddress?.privacy_url ? 'Leer gilt die Adresse aus den Einstellungen.' : 'Ohne Adresse hier oder in den Einstellungen hat der Code keinen Datenschutz-Link.'} Steht die Datenschutzerklärung auf derselben Seite, tragen Sie hier z. B. #datenschutz ein.`} error={fieldErrors.privacy_url}>
          <Input id="form-privacy" class="h-10" inputmode="url" maxlength={500} autocomplete="off" spellcheck={false} placeholder={customerAddress?.privacy_url ?? 'https://www.ihre-praxis.de/datenschutz'} bind:value={privacyUrl} aria-invalid={fieldErrors.privacy_url ? 'true' : undefined} aria-describedby={fieldErrors.privacy_url ? 'form-privacy-hinweis form-privacy-fehler' : 'form-privacy-hinweis'} />
        </Field>
        {#if integration === 'domain'}
          <fieldset class="m-0 grid min-w-0 gap-2 border-0 p-0">
            <legend class="mb-2 text-sm font-medium">Wo steht das Formular?</legend>
            {#each sources as choice (choice.value)}
              <label class="flex min-h-11 cursor-pointer items-start gap-3 rounded-lg border p-3 {fieldSource === choice.value ? 'border-primary' : ''}">
                <input type="radio" class="mt-1 accent-primary" name="field-source" value={choice.value} bind:group={fieldSource} />
                <span class="grid min-w-0"><span class="text-sm font-medium">{choice.label}</span><span class="text-xs text-muted-foreground">{choice.hint}</span></span>
              </label>
            {/each}
            {#if fieldErrors.field_source}<p class="m-0 text-sm text-destructive" role="alert">{fieldErrors.field_source}</p>{/if}
          </fieldset>
          {#if step === 'edit' && selected && fieldSource === 'system'}
            <Field id="form-appearance" label="Aussehen" hint={appearance === 'own' ? (selected.own_template ? 'Dieses Formular hat eigenes HTML, das Sie getrennt ändern.' : 'Dieses Formular bekommt eine Kopie der Vorlage. Sie gilt, sobald Sie sie unter „Eigene Vorlage bearbeiten“ veröffentlichen.') : 'Änderungen an der Vorlage gelten auch hier.'}>
              <select id="form-appearance" class="field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={appearance} disabled={selected.own_template && !canEditHtml} aria-describedby="form-appearance-hinweis">
                <option value="template">Vorlage des Newsletters</option>
                <option value="own">Eigene Vorlage für dieses Formular</option>
              </select>
            </Field>
            {#if appearance === 'own'}
              <Button type="button" variant="outline" class="justify-self-start max-lg:!min-h-11" onclick={() => (editor = { target: selected!.id, name: selected!.name })}>{canEditHtml ? 'Eigene Vorlage bearbeiten' : 'Eigene Vorlage ansehen'}</Button>
            {/if}
          {/if}
          {#if step === 'edit' && selected && (fieldSource !== selected.field_source || (fieldSource === 'system' && !selected.embed_seen_at))}
            <p class="m-0 text-xs text-muted-foreground">Ist der alte Code noch auf Ihrer Website, gilt das erst, wenn Sie den neuen Code einmal eingefügt haben.</p>
          {/if}
          <div class="grid grid-cols-1 items-start gap-4 sm:grid-cols-2">
            <Field id="form-heading" label="Überschrift" hint={'Ersetzt {{heading}}.'} error={fieldErrors.heading}>
              <Input id="form-heading" class="h-10" maxlength={200} autocomplete="off" bind:value={heading} aria-invalid={fieldErrors.heading ? 'true' : undefined} aria-describedby={fieldErrors.heading ? 'form-heading-hinweis form-heading-fehler' : 'form-heading-hinweis'} />
            </Field>
            <Field id="form-button" label="Knopftext" hint={'Ersetzt {{button_label}}.'} error={fieldErrors.button_label}>
              <Input id="form-button" class="h-10" maxlength={80} autocomplete="off" placeholder="Anmelden" bind:value={buttonLabel} aria-invalid={fieldErrors.button_label ? 'true' : undefined} aria-describedby={fieldErrors.button_label ? 'form-button-hinweis form-button-fehler' : 'form-button-hinweis'} />
            </Field>
          </div>
          <Field id="form-consent" label="Einwilligungstext" hint={`Ersetzt {{consent_text}}. Wird mit jeder Anmeldung gespeichert.${step === 'create' ? ' Leer gilt der übliche Satz.' : ''}`} error={fieldErrors.consent_text}>
            <Textarea id="form-consent" class="min-h-20" maxlength={600} bind:value={consentText} aria-invalid={fieldErrors.consent_text ? 'true' : undefined} aria-describedby={fieldErrors.consent_text ? 'form-consent-hinweis form-consent-fehler' : 'form-consent-hinweis'} />
          </Field>
        {/if}
        <MailSwitch
          id="form-mail"
          bind:enabled={confirmationMail}
          enabledHint={tagId ? 'Die Person bestätigt ihre Anmeldung zum Newsletter über einen Link in der Mail. Der Tag wird danach gesetzt, es kommt nur diese eine Mail. Wer schon angemeldet ist, bekommt den Tag ohne Bestätigung.' : 'Die Person bestätigt ihre Anmeldung über einen Link in der Mail.'}
          disabledHint={tagId ? 'Die Person wird sofort angemeldet und bekommt den Tag. Wer sich früher abgemeldet hat, bestätigt die Anmeldung weiterhin per Mail.' : 'Die Person wird sofort angemeldet. Wer sich früher abgemeldet hat, bestätigt die Anmeldung weiterhin per Mail.'}
        />
        <fieldset class="m-0 grid min-w-0 gap-2 border-0 p-0">
          <legend class="mb-2 text-sm font-medium">Schutz vor Bots</legend>
          {#each choices as choice (choice.value)}
            <label class="flex min-h-11 items-start gap-3 rounded-lg border p-3 {protection === choice.value ? 'border-primary' : ''} {choice.off ? 'opacity-60' : 'cursor-pointer'}">
              <input type="radio" class="mt-1 accent-primary" name="bot-protection" value={choice.value} bind:group={protection} disabled={choice.off} />
              <span class="grid min-w-0"><span class="text-sm font-medium">{choice.label}</span><span class="text-xs text-muted-foreground">{choice.hint}</span></span>
            </label>
          {/each}
          {#if fieldErrors.bot_protection}<p class="m-0 text-sm text-destructive" role="alert">{fieldErrors.bot_protection}</p>{/if}
        </fieldset>
        {#if protection === 'turnstile'}
          <Field id="form-site-key" label="Site Key" hint="In Cloudflare: Turnstile, Ihr Widget öffnen, „Site Key“ kopieren." error={fieldErrors.turnstile_site_key}>
            <Input id="form-site-key" class="h-10 font-mono" maxlength={100} autocomplete="off" bind:value={siteKey} aria-invalid={fieldErrors.turnstile_site_key ? 'true' : undefined} aria-describedby={fieldErrors.turnstile_site_key ? 'form-site-key-hinweis form-site-key-fehler' : 'form-site-key-hinweis'} />
          </Field>
          <Field id="form-secret-key" label="Secret Key" hint="In Cloudflare beim selben Widget: „Secret Key“ kopieren. Wird verschlüsselt gespeichert und nie wieder angezeigt." error={fieldErrors.turnstile_secret}>
            <Input id="form-secret-key" type="password" class="h-10 font-mono" maxlength={200} autocomplete="new-password" placeholder={selected?.turnstile_secret_set ? 'hinterlegt – leer = unverändert' : ''} bind:value={secretKey} aria-invalid={fieldErrors.turnstile_secret ? 'true' : undefined} aria-describedby={fieldErrors.turnstile_secret ? 'form-secret-key-hinweis form-secret-key-fehler' : 'form-secret-key-hinweis'} />
          </Field>
        {/if}
        {#if step === 'create'}
          <div class="flex flex-col gap-1.5">
            <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
              <span id="form-publish-label" class="text-sm font-medium">Sofort für alle freischalten</span>
              <span class="flex items-center gap-2">
                <Switch.Root
                  id="form-publish"
                  bind:checked={publishNow}
                  aria-labelledby="form-publish-label"
                  aria-describedby="form-publish-hint"
                  class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none data-[state=checked]:bg-on"
                >
                  <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
                </Switch.Root>
                <span class="w-8 text-sm" aria-hidden="true">{publishNow ? 'An' : 'Aus'}</span>
              </span>
            </div>
            <p id="form-publish-hint" class="m-0 text-xs text-muted-foreground">
              {publishNow ? 'Das Formular ist sofort für alle offen. Einen Test brauchen Sie nicht.' : 'Das Formular nimmt zuerst nur eine Testadresse an. Frei schalten können Sie es später, mit oder ohne Test.'}
            </p>
          </div>
        {/if}
        {#if dialogError}<Alert>{dialogError}</Alert>{/if}
        {#if step === 'edit' && selected}
          <!-- On the phone the rows have no room for it: the form has left this newsletter afterwards. Hidden by CSS,
               not removed, so turning the phone does not close an open assign window. -->
          <div class="sm:hidden">{@render assign(selected, () => { open = false; return load(); })}</div>
        {/if}
        <Dialog.Footer class="sticky -bottom-4 z-10 bg-popover shadow-[0_-8px_12px_-8px_rgb(0_0_0/0.15)] {step === 'edit' ? 'sm:justify-between' : ''}">
          {#if step === 'edit'}
            <Button type="button" variant="destructive" class="max-sm:mt-4" onclick={() => show(selected, 'delete')}>Löschen</Button>
          {/if}
          <div class="flex flex-col-reverse gap-2 sm:flex-row">
            <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
            <Button type="submit" disabled={busy || !name.trim()}>{busy ? 'Wird gespeichert …' : step === 'create' ? 'Anlegen' : 'Speichern'}</Button>
          </div>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>

{#if editor}
  <FormTemplateEditor
    target={editor.target}
    name={editor.name}
    onchanged={htmlChanged}
    onclose={(message) => {
      editor = null;
      if (message) {
        open = false;
        notice = message;
      }
    }}
  />
{/if}
