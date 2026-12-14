// Browser-Skripte, die nicht die Rückfrage vor einer Mail zeigen wollen, beantworten sie mit „Ja“: Jede ändernde
// Anfrage der Seite geht mit der Kopfzeile `X-Mail-Bestaetigt: ja` an die Verwaltung (wie nach „Ja, senden“).
// Mit `zustand.zeigen = true` bleibt die Rückfrage stehen, so prüfen die Tests den Dialog selbst.
// Aufrufe über `context.request` laufen nicht über die Seite; sie setzen die Kopfzeile selbst.
export function mailJa(browser, zustand = { zeigen: false }) {
  const neu = browser.newContext.bind(browser);
  browser.newContext = async (...args) => {
    const ctx = await neu(...args);
    await ctx.route('**/verwaltung/api/**', (route) => {
      const r = route.request();
      if (zustand.zeigen || r.method() !== 'POST') return route.continue();
      return route.continue({ headers: { ...r.headers(), 'x-mail-bestaetigt': 'ja' } });
    });
    return ctx;
  };
  return zustand;
}
