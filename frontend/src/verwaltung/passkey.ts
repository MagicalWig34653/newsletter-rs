// Passkeys im Browser: Optionen vom Server (JSON, Binärfelder base64url) an WebAuthn geben und die Antwort
// wieder als JSON zurückschicken. Der Server prüft alles (src/passkey.rs).

type Json = Record<string, unknown>;

function zuBinaer(s: string): ArrayBuffer {
  const b = atob(s.replace(/-/g, '+').replace(/_/g, '/'));
  const a = new Uint8Array(b.length);
  for (let i = 0; i < b.length; i++) a[i] = b.charCodeAt(i);
  return a.buffer;
}

function zuText(b: ArrayBuffer): string {
  const a = new Uint8Array(b);
  let s = '';
  for (let i = 0; i < a.length; i++) s += String.fromCharCode(a[i]);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

export function passkeysMoeglich(): boolean {
  return typeof window !== 'undefined' && 'PublicKeyCredential' in window && !!navigator.credentials;
}

const mitBinaerId = (liste: unknown) => ((liste as Json[]) ?? []).map((c) => ({ ...c, id: zuBinaer(c.id as string) }));

/** Whether the browser can offer passkeys in the autofill list of the email field. */
export async function autofillAvailable(): Promise<boolean> {
  return passkeysMoeglich() && (await window.PublicKeyCredential.isConditionalMediationAvailable?.()) === true;
}

/**
 * Anmelden und Bestätigen: `navigator.credentials.get()` mit den Optionen des Servers.
 * With `autofill` the request waits (conditional mediation) until a passkey is picked from the field's
 * autofill list, or until the signal aborts it.
 */
export async function passkeyHolen(o: Json, autofill?: AbortSignal): Promise<Json> {
  const publicKey = {
    ...o,
    challenge: zuBinaer(o.challenge as string),
    allowCredentials: mitBinaerId(o.allowCredentials),
  } as unknown as PublicKeyCredentialRequestOptions;
  const conditional = autofill ? { mediation: 'conditional' as const, signal: autofill } : {};
  const c = (await navigator.credentials.get({ publicKey, ...conditional })) as PublicKeyCredential;
  const r = c.response as AuthenticatorAssertionResponse;
  return {
    id: c.id,
    rawId: zuText(c.rawId),
    type: c.type,
    response: {
      clientDataJSON: zuText(r.clientDataJSON),
      authenticatorData: zuText(r.authenticatorData),
      signature: zuText(r.signature),
      userHandle: r.userHandle ? zuText(r.userHandle) : null,
    },
  };
}

/** Einrichten: `navigator.credentials.create()` mit den Optionen des Servers. */
export async function passkeyErzeugen(o: Json): Promise<Json> {
  const user = o.user as Json;
  const publicKey = {
    ...o,
    challenge: zuBinaer(o.challenge as string),
    user: { ...user, id: zuBinaer(user.id as string) },
    excludeCredentials: mitBinaerId(o.excludeCredentials),
  } as unknown as PublicKeyCredentialCreationOptions;
  const c = (await navigator.credentials.create({ publicKey })) as PublicKeyCredential;
  const r = c.response as AuthenticatorAttestationResponse;
  return {
    id: c.id,
    rawId: zuText(c.rawId),
    type: c.type,
    response: {
      clientDataJSON: zuText(r.clientDataJSON),
      attestationObject: zuText(r.attestationObject),
      transports: typeof r.getTransports === 'function' ? r.getTransports() : [],
    },
  };
}

/** Verständlicher Text für Fehler des Browsers. */
export function passkeyFehler(e: unknown): string {
  const name = e instanceof Error ? e.name : '';
  if (name === 'NotAllowedError' || name === 'AbortError')
    return 'Der Vorgang wurde abgebrochen oder hat zu lange gedauert. Bitte noch einmal versuchen.';
  if (name === 'InvalidStateError') return 'Auf diesem Gerät gibt es schon einen Passkey für diesen Zugang.';
  if (name === 'SecurityError') return 'Passkeys gehen nur unter der richtigen Adresse der Verwaltung (mit https).';
  return 'Das hat nicht geklappt. Bitte noch einmal versuchen.';
}

/** Vorschlag für den Namen eines neuen Passkeys aus dem Gerät. */
export function geraetename(): string {
  const ua = navigator.userAgent;
  if (/iPhone/.test(ua)) return 'iPhone';
  if (/iPad/.test(ua)) return 'iPad';
  if (/Android/.test(ua)) return 'Android-Handy';
  if (/Mac OS X/.test(ua)) return 'Mac';
  if (/Windows/.test(ua)) return 'Windows-PC';
  return 'Passkey';
}
