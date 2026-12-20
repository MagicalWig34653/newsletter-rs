-- "Assign to another customer" (card 8466046A, docs/konzept/assign.md). Only additions and one relaxed column: the
-- previous image keeps running after a rollback.

-- A report keeps its numbers when the address moved to another customer.
ALTER TABLE deliveries MODIFY contact_id BIGINT UNSIGNED NULL;

-- Customers between which something was assigned share a link group (NULL = only the customer itself): a reader
-- link is valid on every address of its group. Groups are never split again.
ALTER TABLE mandanten ADD COLUMN link_group BIGINT UNSIGNED NULL;

-- Tag names of a finished send, kept when the send or its tags move.
ALTER TABLE campaigns ADD COLUMN tag_names VARCHAR(1000) NULL;

-- Links of an entry that was merged into another one act on the remaining entry.
CREATE TABLE former_link_tokens (
  token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NOT NULL PRIMARY KEY,
  kind VARCHAR(12) NOT NULL,
  contact_id BIGINT UNSIGNED NOT NULL,
  CONSTRAINT former_link_tokens_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
);

-- Both proofs of consent as they were before two entries were merged.
CREATE TABLE merged_consents (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  contact_id BIGINT UNSIGNED NOT NULL,
  merged_at DATETIME(3) NOT NULL,
  from_customer VARCHAR(200) NOT NULL,
  record TEXT NOT NULL,
  CONSTRAINT merged_consents_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
);

-- The website of the former customer may still submit a moved form for 30 days.
CREATE TABLE former_form_customers (
  public_id CHAR(22) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  customer_id BIGINT UNSIGNED NOT NULL,
  valid_until DATETIME(3) NOT NULL,
  PRIMARY KEY (public_id, customer_id)
);

-- A tag whose entries went on under another tag id: unsubscribe links of older mails still find them.
CREATE TABLE moved_tags (
  old_tag_id BIGINT UNSIGNED NOT NULL,
  new_tag_id BIGINT UNSIGNED NOT NULL,
  PRIMARY KEY (old_tag_id, new_tag_id)
);
