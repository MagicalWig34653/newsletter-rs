// Small JSON interface to the program.

export type Antwort = { status: number; daten: Record<string, unknown> };

export async function api(methode: 'GET' | 'POST', pfad: string, inhalt?: unknown): Promise<Antwort> {
  try {
    const r = await fetch(pfad, {
      method: methode,
      headers: inhalt === undefined ? {} : { 'Content-Type': 'application/json' },
      body: inhalt === undefined ? undefined : JSON.stringify(inhalt),
      cache: 'no-store',
    });
    let daten: Record<string, unknown> = {};
    try {
      daten = await r.json();
    } catch {
      /* no JSON answer */
    }
    return { status: r.status, daten };
  } catch {
    return { status: 0, daten: {} };
  }
}
