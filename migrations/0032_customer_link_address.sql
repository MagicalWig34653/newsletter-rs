-- Address in mails per customer (card 9BE7E000). Only additions: an older image ignores the new columns.
-- link_mode: 'system' (address of the newsletter system, as before), 'subdomain' (own subdomain, way B);
-- 'website' (page on the customer's website, way A) follows. link_url is the checked base of all reader links.
ALTER TABLE mandanten
  ADD COLUMN link_mode VARCHAR(16) NOT NULL DEFAULT 'system' CHECK (link_mode IN ('system', 'subdomain', 'website')),
  ADD COLUMN link_url VARCHAR(300) NULL,
  ADD COLUMN link_checked_at DATETIME(3) NULL;

-- Hosts that serve the public pages of a customer. A host stays with its customer after a change of address
-- (old mails keep working) until someone removes it; no other customer can take it.
CREATE TABLE customer_hosts (
    host        VARCHAR(253) CHARACTER SET ascii COLLATE ascii_general_ci NOT NULL PRIMARY KEY,
    mandant_id  BIGINT UNSIGNED NOT NULL,
    created_at  DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    CONSTRAINT fk_customer_hosts_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
);

-- An opt-in form may override the customer's address for its confirmation link (Lino 18.12.: "Überschreibungen
-- pro Formular"); NULL = the customer's address. The host is also in customer_hosts (same customer).
ALTER TABLE optin_ways
  ADD COLUMN link_host VARCHAR(253) CHARACTER SET ascii COLLATE ascii_general_ci NULL;
