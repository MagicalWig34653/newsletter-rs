// Appended to the served widget script (card 4E74AE45): the status line setting of the administration reaches every
// embed code of a form without a new snippet. An own data-status on the element wins; errors show in any case.
(() => {
  "use strict";

  const widget = window.turnstile;
  const render = widget.render;
  const setting = new URL("v1/status-line", document.currentScript.src);
  const seen = new WeakSet();

  // Shows what the check says while all is well. Errors come up without this (see the embed code).
  function show(box, form) {
    // Embed codes since 0.22 keep the box unseen and reserve a message line under the button: the text goes there, so
    // the form keeps its height. Older codes have the box in plain sight.
    const line = box.style.position === "absolute" ? form.querySelector(".nl-status") : null;
    const copy = document.createElement("span");
    // Screen readers hear the success from the embed code already.
    copy.setAttribute("aria-hidden", "true");
    const tidy = () => {
      const note = box.querySelector(".torwache-status");
      if (!note) return;
      if (!line) {
        note.style.cssText = "";
        return;
      }
      const text = ["running", "done"].includes(note.dataset.state) ? note.textContent : "";
      if (line.firstChild === copy) {
        if (copy.textContent !== text) copy.textContent = text;
      } else if (text && !line.textContent) {
        // Never over a message of the form itself.
        copy.textContent = text;
        line.setAttribute("role", "status");
        line.replaceChildren(copy);
      }
    };
    new MutationObserver(tidy).observe(form, { subtree: true, childList: true, characterData: true });
    tidy();
  }

  widget.render = (target, given = {}) => {
    // The core can draw a seal into the submit button. That is a new look and not switched on yet (card 29214EA5).
    const options = { seal: "off", ...given };
    const element = typeof target === "string" ? document.querySelector(target) : target;
    const form = element?.closest("form.nl-form");
    // The form's identifier: in its id (embed codes with their own script) or only in `action` (the served script).
    const way = form?.id.startsWith("nl-")
      ? form.id.slice(3)
      : form?.getAttribute("action")?.match(/\/api\/ways\/([^/?#]+)/)?.[1];
    // Only embed codes of forms; the signup page brings its setting along itself.
    if (!way || seen.has(element)) return render(target, options);
    seen.add(element);
    const own = options.status ?? element.getAttribute("data-status");
    const id = render(element, own === null ? { ...options, status: "screen-reader" } : options);
    if (own === null) {
      setting.searchParams.set("form", way);
      fetch(setting, { credentials: "omit" })
        .then((response) => response.json())
        .then((answer) => answer.visible === true && show(element, form))
        // Without an answer the line stays hidden; errors show all the same.
        .catch(() => {});
    } else if (own !== "screen-reader" && own !== "hide-complete") {
      // These two keep the success unseen: the widget does that itself, so nothing may be copied or unhidden.
      show(element, form);
    }
    return id;
  };
})();
