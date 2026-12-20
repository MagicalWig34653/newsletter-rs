export async function setStatus(page, label) {
  const button = (name) => page.getByRole('button', { name, exact: true });
  await button('Filter').click();
  await button('Status').click();
  await page.getByRole('dialog').getByLabel(label, { exact: true }).check();
  await page.getByRole('button', { name: /^[\d.]+ Treffer anzeigen$/ }).click();
}
