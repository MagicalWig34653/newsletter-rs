# Concept: deleting customers, creating persons, resetting access

Cards 2599BBF6 and A47DE3A2. As of 20.12.2026. **Concept only, it is built after your yes.** All images are sketches
with invented names. The first pages are enough to decide, the remaining states are in the appendix.

## In short

- **Delete a customer:** first **Stilllegen** (deactivate, reversible), then **Endgültig löschen** by typing in the name.
- **Create a person without an invitation mail:** remove the checkbox, then you get a link to pass on.
- **Reset access:** one clearly named button on the page of the person, instead of „Neuen Einrichtungslink schicken“.

## Your decisions

Fastest: „all as recommended“ or the numbers where you want it differently.

<table><colgroup><col style="width:6%"><col style="width:32%"><col style="width:29%"><col style="width:33%"></colgroup>
<tr><th>No.</th><th>Question</th><th>Recommendation</th><th>The alternative</th></tr>
<tr><td>1</td><td>Delete customers in two steps: first deactivate, then delete for good?</td><td><b>Yes.</b> A mistake can be undone.</td><td>Delete immediately: one step less, but a mistake costs all recipients (image in the appendix).</td></tr>
<tr><td>2</td><td>Does a deactivated customer stay until someone deletes it?</td><td><b>Yes.</b> Nothing disappears by itself.</td><td>Delete automatically after 90 days.</td></tr>
<tr><td>3</td><td>Download the consent proofs before deleting and keep nothing afterwards?</td><td><b>Yes.</b> The proofs belong to the customer.</td><td>The system keeps them locked away for three years. More effort, and you keep data of a former customer.</td></tr>
<tr><td>4</td><td>Delete persons along with it that exist only at this customer?</td><td><b>Yes,</b> with names in the confirmation prompt.</td><td>Delete only once these persons are assigned to another customer.</td></tr>
<tr><td>5</td><td>Without e-mail, a link to pass on?</td><td><b>Yes.</b> The person chooses their password themselves.</td><td>Start password: you then know someone else's password (image in the appendix).</td></tr>
<tr><td>6</td><td>Does everything old fall away on reset as soon as the person uses the link?</td><td><b>Yes,</b> password and all passkeys.</td><td>As today: old passkeys stay valid. With a lost device that is a risk.</td></tr>
<tr><td>7</td><td>May the assistant also delete a customer for good?</td><td><b>Yes,</b> only with a code that you receive by e-mail.</td><td>Only in the UI.</td></tr>
<tr><td>8</td><td>Does the assistant show the link to pass on?</td><td><b>No,</b> it would stay in the chat history. Creating works, you fetch the link in the UI.</td><td>Yes: everything stays in the chat. Whoever reads the history can set up the access as long as the link is valid.</td></tr>
</table>

<div style="break-before:page"></div>

## Flow 1: delete a customer

Only whoever administers all customers may do this. The way: **Kunden → Stilllegen → Endgültig löschen**.

<table><colgroup><col style="width:70%"><col style="width:30%"></colgroup>
<tr><td><b>1. Deactivate.</b> The confirmation prompt says what applies from now on. Running and scheduled sends stop.<br><br><img src="../bilder/customers-users-concept/steps/a1-archive-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a1-archive-phone.png"></td></tr>
<tr><td><b>2. Deactivated.</b> All data is still there. „Wieder einschalten“ brings the customer back; you then restart stopped sends yourself.<br><br><img src="../bilder/customers-users-concept/steps/a2-archived-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a2-archived-phone.png"></td></tr>
<tr><td><b>3. Delete for good.</b> With figures, names of the affected persons and download of the proofs. The button only becomes active with the right name.<br><br><img src="../bilder/customers-users-concept/steps/a3-delete-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a3-delete-phone.png"></td></tr>
<tr><td><b>4. Deleted.</b> All or nothing: if something fails, everything stays as before.<br><br><img src="../bilder/customers-users-concept/steps/a4-deleted-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a4-deleted-phone.png"></td></tr>
</table>

<div style="break-before:page"></div>

### What happens to the data

| Data | Deactivated | Deleted for good |
|---|---|---|
| Recipients and consent proofs | stay | gone, downloadable beforehand (question 3) |
| Drafts, sends, reports | stay, sends stopped | gone |
| Photos | stay | gone, also in mails already sent |
| Templates | – | There are no own templates. The texts of the confirmation mail are gone. |
| Tags, forms, groups, own address | stay, forms accept nothing | gone |
| Mail server, website key | stay | gone. The form on the customer's website should then go too. |
| Persons | cannot view or change anything there | Whoever has further customers only loses this one. Whoever is only here: question 4. Whoever administers all customers stays. |
| Unsubscribe links in old mails | keep working | lead to a page „Diese Adresse bekommt keine Mails mehr“ |
| Audit log | stays, with an entry | gone. At the first customer one line remains: who, when, which customer, how many recipients. |

In backups the data remains until these are overwritten. The **first customer** cannot be deleted, login and
invitation mails go through it. So at least one customer always remains.

### How long do the proofs have to be kept?

The GDPR names no fixed period. You must be able to prove a consent as long as you rely on it (Art. 7), and
afterwards as long as someone might raise claims. Usual for this are **three years to the end of the year** (§§ 195, 199 BGB). The five
years from § 7a UWG apply only to telephone advertising. The obligation is on the customer, not on you as the service provider. Hence the
recommendation: the customer gets the proofs, you keep nothing. This is my assessment, not legal advice.

The recipient list that can be downloaded today is not enough for this: IP addresses and the version of the
consent text are missing. Therefore a download of its own with both is built.

<div style="break-before:page"></div>

## Flow 2: create a person, also without e-mail

Everywhere it is now called **Person**. The button „Benutzer einladen“ becomes **„Person anlegen“**.

<table><colgroup><col style="width:70%"><col style="width:30%"></colgroup>
<tr><td><b>1. Create.</b> „Per E-Mail schicken“ is on as today. Without the checkbox the button is called „Anlegen ohne E-Mail“.<br><br><img src="../bilder/customers-users-concept/steps/b1-add-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/b1-add-phone.png"></td></tr>
<tr><td><b>2. Pass on the link,</b> for example by messenger. It is valid for 48 hours and once.<br><br><img src="../bilder/customers-users-concept/steps/b2-link-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/b2-link-phone.png"></td></tr>
<tr><td><b>3. Catch up later.</b> As long as the access is not set up, the page of the person offers both: e-mail or link.<br><br><img src="../bilder/customers-users-concept/steps/b3-pending-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/b3-pending-phone.png"></td></tr>
</table>

- The UI shows the link **only as long as the access was never set up**. Otherwise someone from the
  administration could sign in as another person.
- A new customer without a mail server also gets its first persons this way.
- If the person already has access at another customer, they need no link. It says so there.

<div style="break-before:page"></div>

## Flow 3: reset access

<table><colgroup><col style="width:70%"><col style="width:30%"></colgroup>
<tr><td><b>1. Page of the person.</b> The button is at „Anmeldung“ and says below it what happens.<br><br><img src="../bilder/customers-users-concept/steps/c1-person-desktop.png" style="max-height:86mm"></td><td><img src="../bilder/customers-users-concept/steps/c1-person-phone.png" style="max-height:102mm"></td></tr>
<tr><td><b>2. The link is on its way.</b> Until the person uses it, the old access stays valid. If someone has to be out immediately, „Zugang sperren“ is right.<br><br><img src="../bilder/customers-users-concept/steps/c2-reset-sent-desktop.png" style="max-height:86mm"></td><td><img src="../bilder/customers-users-concept/steps/c2-reset-sent-phone.png" style="max-height:102mm"></td></tr>
</table>

- **Does the button reach you?** Yes. The predecessor has existed since version 0.6.0. Your server offers the assistant
  tools that are only included from 0.11.2 on, so it is newer. For yourself and for locked persons the
  button is missing.
- **Does this give a new password?** Yes. Exception: whoever administers all customers and has no second factor can only
  set up a passkey. The text at the button then says so.
- „Passwort vergessen?“ on the login page stays as it is.

## In the assistant

The same rights and the same audit log entry as in the UI:

- **Customers:** create, rename, deactivate, switch on again, download proofs, delete for good (question 7).
- **Persons:** create with or without e-mail, send the invitation later, reset access. It does not show the link (question 8).

## Order and limits

1. First **A47DE3A2** (small): checkbox, link, new button name. Builds on the page of the person that is currently being
   created with 8466046A.
2. Then **2599BBF6** (large): deactivating takes effect at every input and output, plus download and deletion.

Not included: assigning objects to another customer (8466046A, already in progress), roles per customer (7425E3BB; if they come,
the sketches say „Rolle“ instead of „Gruppen“) and deleting individual persons (locking is enough for now).

**To check during the build:**

- After deleting, no row of the customer remains, and none is missing for the others.
- What was assigned to another customer before stays, including old unsubscribe links.
- A deactivated customer accepts no signup by any route.
- Persons without a customer do not silently end up at the first customer. The program does that today at startup.

<div style="break-before:page"></div>

## Appendix: further states

### Customers

<p><img alt="Delete: name does not match yet" src="../bilder/customers-users-concept/a5-delete-mismatch.png" style="max-height:108mm"></p>

<p><img alt="Delete while mails are still on the way" src="../bilder/customers-users-concept/a6-delete-waiting.png" style="max-height:108mm"></p>

<p><img alt="Deleting did not work" src="../bilder/customers-users-concept/a7-delete-failed.png" style="max-height:108mm"></p>

<p><img alt="Only the first customer" src="../bilder/customers-users-concept/a8-only-first.png" style="max-height:108mm"></p>

<p><img alt="Signup page of the deactivated customer" src="../bilder/customers-users-concept/a9-signup-paused.png" style="max-height:108mm"></p>

<p><img alt="Person of the deactivated customer signs in" src="../bilder/customers-users-concept/a10-member-paused.png" style="max-height:108mm"></p>

<p><img alt="Old unsubscribe link after deletion" src="../bilder/customers-users-concept/a11-old-link.png" style="max-height:108mm"></p>

<p><img alt="Customers: loading" src="../bilder/customers-users-concept/a12-loading.png" style="max-height:108mm"></p>

<p><img alt="Customers: loading failed" src="../bilder/customers-users-concept/a13-load-error.png" style="max-height:108mm"></p>

<p><img alt="Customers without the right" src="../bilder/customers-users-concept/a14-no-access.png" style="max-height:108mm"></p>

### Persons

<p><img alt="Create person with e-mail" src="../bilder/customers-users-concept/b4-add-with-mail.png" style="max-height:108mm"></p>

<p><img alt="Person created, e-mail is on its way" src="../bilder/customers-users-concept/b5-invited.png" style="max-height:108mm"></p>

<p><img alt="Person created, e-mail did not go out" src="../bilder/customers-users-concept/b6-mail-failed.png" style="max-height:108mm"></p>

<p><img alt="Person already has access" src="../bilder/customers-users-concept/b7-known-person.png" style="max-height:108mm"></p>

<p><img alt="Reset when no password is allowed" src="../bilder/customers-users-concept/c3-reset-passkey-only.png" style="max-height:108mm"></p>

<p><img alt="Reset: e-mail did not go out" src="../bilder/customers-users-concept/c4-reset-failed.png" style="max-height:108mm"></p>

<div style="break-before:page"></div>

### Variants not recommended

<p><img alt="Variant delete immediately" src="../bilder/customers-users-concept/v1-delete-at-once.png" style="max-height:108mm"></p>

<p><img alt="Variant start password" src="../bilder/customers-users-concept/v2-start-password.png" style="max-height:108mm"></p>
