// Kleine JSON-Schnittstelle zum Programm.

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
      /* keine JSON-Antwort */
    }
    return { status: r.status, daten };
  } catch {
    return { status: 0, daten: {} };
  }
}
