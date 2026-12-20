<script lang="ts">
  import { onMount } from 'svelte';
  import { anfrage, app, href, zeit } from '../api.svelte';
  import Ladefehler from '../Ladefehler.svelte';
  import Laden from '../Laden.svelte';

  type Zeile = { at: string; benutzer: string | null; actor: string; action: string; object_type: string; object_id: number | null; objekt: string | null; details: string };
  let zeilen = $state<Zeile[] | null>(null);
  let fehler = $state<string | null>(null);

  async function laden() {
    fehler = null;
    const r = await anfrage<{ zeilen: Zeile[] }>('GET', 'protokoll');
    if (r.status === 200) zeilen = r.daten.zeilen;
    else fehler = r.fehler;
  }
  onMount(laden);

  const WAS: Record<string, string> = {
    'benutzer.anlegen': 'Benutzer eingeladen',
    'benutzer.sperren': 'Benutzer gesperrt',
    'benutzer.entsperren': 'Benutzer entsperrt',
    'benutzer.kunde_hinzu': 'Benutzer bei diesem Kunden hinzugefügt',
    'benutzer.kunde_entfernt': 'Benutzer von diesem Kunden entfernt',
    assigned_in: 'Von einem anderen Kunden zugewiesen',
    assigned_out: 'Einem anderen Kunden zugewiesen',
    'benutzer.gruppen': 'Gruppen eines Benutzers geändert',
    'benutzer.einrichten': 'Passkey über Link eingerichtet',
    'benutzer.link': 'Einrichtungslink geschickt',
    'passkey.anlegen': 'Passkey angelegt',
    'passkey.umbenennen': 'Passkey umbenannt',
    'passkey.entfernen': 'Passkey entfernt',
    'gruppe.anlegen': 'Gruppe angelegt',
    'gruppe.rechte': 'Rechte einer Gruppe geändert',
    'gruppe.newsletter': 'Newsletter einer Gruppe geändert',
    'newsletter.aendern': 'Name oder Kennung eines Newsletters geändert',
    'kontakt.anlegen': 'Empfänger hinzugefügt',
    'kontakt.abmelden': 'Empfänger abgemeldet',
    'kontakt.aendern': 'Neue Adresse eingetragen',
    'kontakt.aendern_verwerfen': 'Neue Adresse verworfen',
    'kontakt.export': 'Empfänger exportiert',
    'versand.anlegen': 'Entwurf angelegt',
    'versand.aendern': 'Entwurf geändert',
    'versand.test': 'Test-Mail verschickt',
    'versand.freigeben': 'Versand freigegeben',
    'versand.anhalten': 'Versand angehalten',
    'versand.fortsetzen': 'Versand fortgesetzt',
    'import.ausfuehren': 'Import ausgeführt',
  };
  const wer = (z: Zeile) => z.benutzer ?? (z.actor === 'cli' ? 'Server (Befehlszeile)' : z.actor === 'mcp' ? 'Assistent' : 'System');
</script>

<h2 class="text-base">Protokoll</h2>
<p class="text-sm text-muted-foreground">Wer wann was geändert hat. Ohne E-Mail-Adressen von Empfängern.</p>

<div class="page-scroll">
  {#if fehler}
    <Ladefehler text={fehler} erneut={laden} />
  {:else if !zeilen}
    <Laden />
  {:else if zeilen.length === 0}
    <p class="text-sm text-muted-foreground">Noch keine Einträge.</p>
  {:else}
    <ul class="m-0 flex list-none flex-col divide-y rounded-xl border p-0">
      {#each zeilen as z, i (i)}
        <li class="flex flex-col gap-0.5 px-4 py-2.5 text-sm sm:flex-row sm:items-baseline sm:gap-4">
          <span class="shrink-0 text-xs text-muted-foreground sm:w-40">{zeit(z.at)}</span>
          <span class="min-w-0 flex-1">
            <strong class="font-medium">{wer(z)}</strong>: {WAS[z.action] ?? 'Sonstige Änderung'}{#if z.objekt && !z.action.startsWith('assigned_')}{z.object_type === 'campaign' ? `: „${z.objekt}“` : `: ${z.objekt}`}{/if}{z.details ? ` – ${z.details}` : ''}
            {#if z.object_type === 'contact' && z.object_id && app.darf('kontakte.lesen')}
              · <a class="text-brand underline-offset-2 hover:underline" href={href(`/empfaenger/${z.object_id}`)}>Empfänger ansehen</a>
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</div>
