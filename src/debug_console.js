// Wraps the served widget script (card 77D0D146): while the newsletter's switch is on, every step of the check is
// logged to the browser console; without it nothing is written. The widget gets its own `fetch` and `Worker`, so only
// its own requests and its own computing are seen. Steps are kept until the server has said whether to write them.
// Never logged: addresses, tasks, solutions' tokens.
((widgetScript) => {
  "use strict";

  const source = new URL(document.currentScript.src);
  let wanted = null;
  const held = [];
  const write = (step, details) => console.log(`[Torwache] ${step}`, details === undefined ? "" : JSON.stringify(details));
  const log = (step, details) => {
    if (wanted) write(step, details);
    else if (wanted === null) held.push([step, details]);
  };

  const asked = new Set();
  function ask(sitekey) {
    if (asked.has(sitekey)) return;
    asked.add(sitekey);
    const url = new URL("v1/debug", source);
    url.searchParams.set("sitekey", sitekey);
    window.fetch(url, { credentials: "omit" })
      .then((response) => response.json())
      .then((answer) => answer.console === true)
      .catch(() => false)
      .then((on) => {
        wanted = wanted || on;
        for (const [step, details] of held.splice(0)) if (wanted) write(step, details);
      });
  }

  async function loggedFetch(url, init) {
    const task = String(url).endsWith("challenge");
    const what = task ? "task request" : "solution";
    if (task) {
      const request = JSON.parse(init.body);
      ask(request.sitekey);
      log("task requested", request);
    } else log("solution sent");
    let response;
    try {
      response = await window.fetch(url, init);
    } catch (error) {
      log(`${what} failed: no answer`, String(error));
      throw error;
    }
    const answer = await response.clone().json().catch(() => ({}));
    if (!response.ok) log(`${what} failed`, { status: response.status, reason: answer.reason });
    else if (task) log("task received", { bits: answer.bits, min_age_ms: answer.min_age_ms });
    else log("check passed");
    return response;
  }

  class LoggedWorker extends window.Worker {
    postMessage(task) {
      const started = performance.now();
      const ms = () => Math.round(performance.now() - started);
      log("computing started", { bits: task.bits });
      this.addEventListener("message", ({ data }) => log("solution found", { nonce: data, ms: ms() }));
      this.addEventListener("error", () => log("computing failed", { ms: ms() }));
      super.postMessage(task);
    }
  }

  widgetScript(loggedFetch, LoggedWorker);

  const widget = window.turnstile;
  const render = widget.render;
  const failures = ["retry", "unavailable"];
  widget.render = (target, options) => {
    const id = render(target, options);
    const element = typeof target === "string" ? document.querySelector(target) : target;
    log("widget set up", { sitekey: options?.sitekey ?? element.getAttribute("data-sitekey") });
    let last = "idle";
    new MutationObserver(() => {
      const state = element.querySelector(".torwache-status")?.dataset.state;
      if (!state || state === last) return;
      last = state;
      log(failures.includes(state) ? `check failed (${state})` : `status: ${state}`);
    }).observe(element, { subtree: true, childList: true, attributes: true, attributeFilter: ["data-state"] });
    return id;
  };
  for (const name of ["execute", "reset", "remove"]) {
    const call = widget[name];
    widget[name] = (target) => {
      log(`widget ${name}`);
      return call(target);
    };
  }
})
