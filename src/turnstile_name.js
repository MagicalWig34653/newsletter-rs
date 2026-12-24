// End of the served protection script: whose `window.turnstile` is from here on.
if (before) window.turnstile = before;
else if (document.querySelector('.nl-turnstile, script[src^="https://challenges.cloudflare.com/turnstile/"]')) delete window.turnstile;
