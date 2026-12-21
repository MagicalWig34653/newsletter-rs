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
  import Field from '../Feld.svelte';
  import Assign from '../Assign.svelte';
  import LoadError from '../Ladefehler.svelte';
  import Loading from '../Laden.svelte';
  import MailSwitch from '../MailSchalter.svelte';
  import Alert from '../Meldung.svelte';

  type Integration = 'domain' | 'php';
  type AddressMode = 'default' | 'subdomain' | 'website';
  /** The customer's default address (Einstellungen), as the forms page needs it for the first choice. */
  type CustomerAddress = {
    mode: 'system' | 'subdomain' | 'website';
    host: string | null;
    website_url: string | null;
    system_url: string;
    website_key: boolean;
  };
  type Step = 'create' | 'edit' | 'delete' | 'code' | 'test';
  type Way = {
    id: number;
    name: string;
    tag_id: number;
    tag_name: string;
    integration: Integration;
    turnstile: boolean;
    turnstile_site_key: string | null;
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
  };
  type Tag = { id: number; name: string };

  let ways = $state<Way[] | null>(null);
  let tags = $state<Tag[]>([]);
  let customerAddress = $state<CustomerAddress | null>(null);
  let loadError = $state(false);
  let notice = $state('');
  const canEdit = $derived(hasPermission('newsletter.verwalten'));
  const canSetAddress = $derived(hasPermission('kunde.verwalten'));
  const integrationLabel = (value: Integration) => value === 'php' ? 'PHP-Bibliothek' : 'HTML-Code';
  const modeOf = (way: Way | null): AddressMode => way?.link_page ? 'website' : way?.link_host ? 'subdomain' : 'default';
  const bare = (url: string) => url.replace(/^https?:\/\//, '');
  /** Address and way of the customer's default, e.g. "news.ihre-praxis.de, Eigene Domain (DNS)". */
  const defaultAddress = $derived.by(() => {
    const a = customerAddress;
    if (a?.mode === 'subdomain' && a.host) return `${a.host}, Eigene Domain (DNS)`;
    if (a?.mode === 'website' && a.website_url) return `${bare(a.website_url)}, Über Ihre Website (SDK)`;
    return a ? `${bare(a.system_url)}, Adresse des Newsletter-Systems` : '';
  });

  async function load() {
    loadError = false;
    const [formsResult, tagsResult, addressResult] = await Promise.all([
      request<Way[]>('GET', 'ways'),
      request<Tag[]>('GET', 'tags'),
      request<CustomerAddress>('GET', 'link-address'),
    ]);
    if (formsResult.status === 200 && tagsResult.status === 200 && addressResult.status === 200) {
      ways = formsResult.data;
      tags = tagsResult.data;
      customerAddress = addressResult.data;
      return true;
    }
    loadError = true;
    return false;
  }
  onMount(load);

  let open = $state(false);
  let step = $state<Step>('create');
  let selected = $state<Way | null>(null);
  let name = $state('');
  let tagId = $state(0);
  let integration = $state<Integration>('domain');
  let confirmationMail = $state(true);
  let turnstile = $state(false);
  let siteKey = $state('');
  // Without the confirmation mail the bot check is mandatory.
  const botCheck = $derived(turnstile || !confirmationMail);
  let email = $state('');
  let addressMode = $state<AddressMode>('default');
  let linkHost = $state('');
  let linkPage = $state('');
  let fieldErrors = $state<Record<string, string>>({});
  let dialogError = $state('');
  let busy = $state(false);
  let copied = $state(false);

  function show(way: Way | null, next: Step) {
    selected = way;
    step = next;
    name = way?.name ?? '';
    tagId = way?.tag_id ?? tags[0]?.id ?? 0;
    integration = way?.integration ?? 'domain';
    confirmationMail = way?.confirmation_mail ?? true;
    turnstile = way?.turnstile ?? false;
    siteKey = way?.turnstile_site_key ?? '';
    email = way?.test_email ?? '';
    addressMode = modeOf(way);
    linkHost = way?.link_host ?? '';
    linkPage = way?.link_page ?? '';
    fieldErrors = {};
    dialogError = '';
    copied = false;
    open = true;
  }

  async function submit(path: string, payload?: unknown, afterSave?: (id: number) => Promise<Problem>) {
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
    const loaded = await load();
    busy = false;
    if (!loaded) {
      open = false;
      return;
    }
    const updated = ways?.find((way) => way.id === (response.data.id ?? current?.id));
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
      if (updated?.status === 'published' && operation === 'test') notice = `„${updated.name}“ ist für alle frei.`;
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

  async function save(event: SubmitEvent) {
    event.preventDefault();
    const payload = {
      name: name.trim(), tag_id: tagId, integration, confirmation_mail: confirmationMail,
      turnstile: botCheck, turnstile_site_key: siteKey.trim() || null,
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
    void submit(`ways/${selected!.id}`, payload);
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

  const addressHints: Record<AddressMode, string> = {
    default: 'Der Link in der Bestätigungs-Mail führt zur Adresse, die Sie in den Einstellungen gewählt haben. Abmeldelinks laufen immer über diese Adresse.',
    subdomain: 'Nur der Link in der Bestätigungs-Mail dieses Formulars führt auf eine eigene Adresse. Abmeldelinks laufen weiter über den Standard des Kunden.',
    website: 'Nur der Link in der Bestätigungs-Mail dieses Formulars führt auf eine Seite Ihrer Website. Abmeldelinks laufen weiter über den Standard des Kunden.',
  };

  function mailLink(way: Way) {
    return href(`/tags?mail=${way.tag_id}`);
  }
</script>

<PageHeader title="Formulare" description="Richten Sie Formulare für Ihre Website ein und testen Sie den Eintrag, bevor Sie sie freischalten.">
  {#snippet actions()}
    {#if canEdit && ways?.length}
      <Button onclick={() => show(null, 'create')}><Plus size={16} aria-hidden="true" />Neues Formular</Button>
    {/if}
  {/snippet}
</PageHeader>

{#if ways && !canEdit}<p class="text-sm text-muted-foreground">Sie dürfen Formulare ansehen, aber nicht ändern.</p>{/if}
{#if notice}<p class="text-sm font-medium" role="status">{notice}</p>{/if}
<div class="page-scroll">
  {#if loadError}
    <LoadError message="Die Formulare konnten nicht geladen werden." retry={load} />
  {:else if !ways}
    <Loading rows={2} />
  {:else if ways.length === 0}
    <div class="content-enter rounded-xl border border-dashed p-8 text-center text-sm text-muted-foreground">
      <p class="m-0 font-medium text-foreground">Noch keine Formulare.</p>
      {#if canEdit && tags.length}
        <p class="mt-1 mb-0">Legen Sie eines an, zum Beispiel „Shop-Eröffnung“. Danach bekommen Sie den Code für Ihre Website.</p>
        <Button class="mt-3" onclick={() => show(null, 'create')}><Plus size={16} aria-hidden="true" />Neues Formular</Button>
      {:else if canEdit}
        <p class="mt-1 mb-0">Jedes Formular setzt einen Tag. Legen Sie zuerst unter <a class="underline underline-offset-2" href={href('/tags')}>Tags</a> einen an.</p>
      {/if}
    </div>
  {:else}
    <ul class="content-enter m-0 flex list-none flex-col gap-2 p-0">
      {#each ways as way (way.id)}
        <li class="flex flex-col gap-3 rounded-xl border p-4 sm:flex-row sm:items-center sm:justify-between">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
              <span class="font-medium [overflow-wrap:anywhere]">{way.name}</span>
              <span class="rounded-full border bg-muted px-2 py-0.5 text-xs font-medium">{way.status === 'test' ? 'Test' : 'Für alle frei'}</span>
            </div>
            <span class="mt-1 block text-sm text-muted-foreground">
              {integrationLabel(way.integration)} · Setzt den Tag <a class="underline underline-offset-2" href={href(`/empfaenger?tag=${way.tag_id}`)}>„{way.tag_name}“</a>
              · {way.confirmation_mail ? 'mit Bestätigungs-Mail' : 'ohne Bestätigungs-Mail'}{way.turnstile ? ' · mit Sicherheitsprüfung' : way.confirmation_mail ? '' : ' · nimmt keine Einträge an: Sicherheitsprüfung fehlt'}{way.link_page ? ` · Bestätigung: Über Ihre Website (SDK), ${bare(way.link_page)}` : way.link_host ? ` · Bestätigung: Eigene Domain (DNS), ${way.link_host}` : ''}
            </span>
          </div>
          <div class="flex shrink-0 flex-wrap gap-2">
            {#if way.status === 'test' && canEdit}
              <Button class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`Einbau und Test für „${way.name}“`} onclick={() => show(way, way.test_email ? 'test' : 'code')}>Einbau und Test</Button>
            {:else}
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`Code für „${way.name}“ anzeigen`} onclick={() => show(way, 'code')}>Code anzeigen</Button>
            {/if}
            {#if canEdit}
              <Button variant="outline" class="min-h-11 flex-1 sm:min-h-9 sm:flex-none" aria-label={`„${way.name}“ bearbeiten`} onclick={() => show(way, 'edit')}>Bearbeiten</Button>
            {/if}
            <Assign type="form" ids={[way.id]} what={`Formular „${way.name}“`} ariaLabel={`Formular „${way.name}“ einem anderen Kunden zuweisen`} ondone={load} />
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<Dialog.Root bind:open>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl">
    {#if step === 'code' && selected}
      <Dialog.Header>
        <Dialog.Title>Code für „{selected.name}“</Dialog.Title>
        <Dialog.Description>{selected.install_instructions}</Dialog.Description>
      </Dialog.Header>
      <div class="grid gap-2">
        <Button class="justify-self-start" variant="outline" onclick={copy}>{copied ? 'Kopiert' : 'Code kopieren'}</Button>
        <Textarea id="form-code" class="h-52 font-mono text-xs [field-sizing:fixed]" readonly value={selected.snippet} aria-label="Code für die Website" />
      </div>
      {#if canEdit && selected.status === 'test'}
        <Dialog.Footer>
          <Button onclick={() => show(selected, 'test')}>Test vorbereiten</Button>
        </Dialog.Footer>
      {/if}
    {:else if step === 'test' && selected}
      <Dialog.Header>
        <Dialog.Title>Test für „{selected.name}“</Dialog.Title>
        <Dialog.Description>Bis zur Freischaltung nimmt das Formular nur die Testadresse an. Beim Test wird der Tag wie im späteren Betrieb gesetzt.</Dialog.Description>
      </Dialog.Header>
      {#if selected.tested}
        <p class="text-sm" role="status">Der Testeintrag war erfolgreich. Nach dem Freischalten können sich alle auf Ihrer Website eintragen.</p>
      {:else}
        <form class="grid gap-3" onsubmit={(event) => {
          event.preventDefault();
          void submit(`ways/${selected!.id}/test`, { email: email.trim() });
        }}>
          <Field id="form-test-email" label="Testadresse" hint="Nutzen Sie eine eigene Adresse, mit der Sie sich für diesen Tag noch nicht eingetragen haben." error={fieldErrors.email}>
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
    {:else if step === 'delete' && selected}
      <Dialog.Header>
        <Dialog.Title>Formular „{selected.name}“ löschen?</Dialog.Title>
        <Dialog.Description>Wo der Code eingebaut ist, kann sich danach niemand mehr eintragen. Der Tag „{selected.tag_name}“ und alle Einträge bleiben.</Dialog.Description>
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
        <Field id="form-name" label="Name" hint="Nur für Sie. Er erscheint als Herkunft beim Eintrag." error={fieldErrors.name}>
          <Input id="form-name" class="h-10" maxlength={100} autocomplete="off" required bind:value={name} aria-invalid={fieldErrors.name ? 'true' : undefined} aria-describedby={fieldErrors.name ? 'form-name-hinweis form-name-fehler' : 'form-name-hinweis'} />
        </Field>
        {#if canSetAddress && confirmationMail}
          <Field id="form-address" label="Adresse für Bestätigungen" hint={addressMode === 'default' && defaultAddress ? `Zurzeit: ${defaultAddress}. ${addressHints.default}` : addressHints[addressMode]} error={fieldErrors.link_address}>
            <select id="form-address" class="field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={addressMode} aria-describedby={fieldErrors.link_address ? 'form-address-hinweis form-address-fehler' : 'form-address-hinweis'}>
              <option value="default">Standard des Kunden{defaultAddress ? ` (${defaultAddress})` : ''}</option>
              <option value="subdomain">Eigene Domain (DNS)</option>
              <option value="website">Über Ihre Website (SDK)</option>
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
        <Field id="form-tag" label="Tag" hint="Diesen Tag bekommt, wer sich einträgt." error={fieldErrors.tag_id}>
          <select id="form-tag" class="field-select h-10 w-full min-w-0 rounded-lg border border-input bg-transparent px-3 text-sm dark:bg-input/30" bind:value={tagId} aria-describedby={fieldErrors.tag_id ? 'form-tag-hinweis form-tag-fehler' : 'form-tag-hinweis'}>
            {#each tags as tag (tag.id)}<option value={tag.id}>{tag.name}</option>{/each}
          </select>
        </Field>
        <MailSwitch
          id="form-mail"
          bind:enabled={confirmationMail}
          enabledHint="Die Person bestätigt den Eintrag über einen Link in der Mail."
          disabledHint="Die Person wird sofort eingetragen. Wer sich früher für diesen Tag ausgetragen hat, bestätigt den neuen Eintrag weiterhin per Mail."
        />
        {#if selected && tagId === selected.tag_id}
          <a class="w-fit text-sm underline underline-offset-2" href={mailLink(selected)}>Bestätigungs-Mail bearbeiten</a>
        {/if}
        <div class="flex flex-col gap-1.5">
          <div class="flex min-h-11 flex-wrap items-center justify-between gap-x-4 gap-y-1">
            <span id="form-turnstile-label" class="text-sm font-medium">Sicherheitsprüfung (Cloudflare Turnstile)</span>
            <span class="flex items-center gap-2">
              <Switch.Root
                id="form-turnstile"
                checked={botCheck}
                disabled={!confirmationMail}
                onCheckedChange={(value) => (turnstile = value)}
                aria-labelledby="form-turnstile-label"
                aria-describedby="form-turnstile-hint"
                class="relative inline-flex h-7 w-12 shrink-0 cursor-pointer items-center rounded-full border border-transparent bg-muted-foreground transition-colors focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none data-disabled:cursor-default data-[state=checked]:bg-primary data-disabled:opacity-70"
              >
                <Switch.Thumb class="pointer-events-none block size-5 translate-x-1 rounded-full bg-background transition-transform data-[state=checked]:translate-x-6" />
              </Switch.Root>
              <span class="w-8 text-sm" aria-hidden="true">{botCheck ? 'An' : 'Aus'}</span>
            </span>
          </div>
          <p id="form-turnstile-hint" class="m-0 text-xs text-muted-foreground">
            {!confirmationMail ? 'Ohne Bestätigungs-Mail Pflicht: Sonst könnte jedes Programm fremde Adressen eintragen. Das Geheimnis dazu steht in den Einstellungen; ohne beide Schlüssel nimmt das Formular keine Einträge an.' : botCheck ? 'Cloudflare prüft, ob ein Mensch das Formular ausfüllt. Das Geheimnis dazu steht in den Einstellungen.' : 'Ein verstecktes Feld hält einfache Programme vom Eintragen ab.'}
          </p>
        </div>
        {#if botCheck}
          <Field id="form-site-key" label="Websiteschlüssel von Turnstile" hint="Steht in Cloudflare unter Turnstile bei Ihrer Website." error={fieldErrors.turnstile_site_key}>
            <Input id="form-site-key" class="h-10 font-mono" maxlength={100} autocomplete="off" bind:value={siteKey} aria-invalid={fieldErrors.turnstile_site_key ? 'true' : undefined} aria-describedby={fieldErrors.turnstile_site_key ? 'form-site-key-hinweis form-site-key-fehler' : 'form-site-key-hinweis'} />
          </Field>
        {/if}
        {#if dialogError}<Alert>{dialogError}</Alert>{/if}
        <Dialog.Footer class={step === 'edit' ? 'sm:justify-between' : ''}>
          {#if step === 'edit'}
            <Button type="button" variant="destructive" onclick={() => show(selected, 'delete')}>Löschen</Button>
          {/if}
          <div class="flex flex-col-reverse gap-2 sm:flex-row">
            <Button type="button" variant="outline" onclick={() => (open = false)}>Abbrechen</Button>
            <Button type="submit" disabled={busy || !name.trim() || !tagId}>{busy ? 'Wird gespeichert …' : step === 'create' ? 'Anlegen' : 'Speichern'}</Button>
          </div>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>
