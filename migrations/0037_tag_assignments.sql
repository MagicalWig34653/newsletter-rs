-- Address tags part 1 (card BD23868F). Additive only: the previous image keeps running after a rollback.
-- Contact groups only order addresses; no send query reads these tables.
CREATE TABLE contact_groups (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  name VARCHAR(100) NOT NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  UNIQUE KEY contact_groups_name (mandant_id, name),
  CONSTRAINT contact_groups_customer FOREIGN KEY (mandant_id) REFERENCES mandanten (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE contact_group_members (
  group_id BIGINT UNSIGNED NOT NULL,
  contact_id BIGINT UNSIGNED NOT NULL,
  added_at DATETIME(3) NOT NULL,
  PRIMARY KEY (group_id, contact_id),
  KEY contact_group_members_contact (contact_id),
  CONSTRAINT contact_group_members_group FOREIGN KEY (group_id) REFERENCES contact_groups (id) ON DELETE CASCADE,
  CONSTRAINT contact_group_members_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Confirmation mails requested by staff; sent by the send loop under the limits of the mail server.
-- tag_id 0 = the newsletter itself. `token` is the link of the open request the mail belongs to.
CREATE TABLE confirmation_queue (
  id BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  contact_id BIGINT UNSIGNED NOT NULL,
  tag_id BIGINT UNSIGNED NOT NULL,
  token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
  attempts INT UNSIGNED NOT NULL DEFAULT 0,
  next_attempt_at DATETIME(3) NOT NULL,
  locked_at DATETIME(3) NULL,
  sent_at DATETIME(3) NULL,
  failed_at DATETIME(3) NULL,
  last_error VARCHAR(500) NULL,
  UNIQUE KEY confirmation_queue_target (contact_id, tag_id),
  KEY confirmation_queue_due (sent_at, failed_at, next_attempt_at),
  CONSTRAINT confirmation_queue_contact FOREIGN KEY (contact_id) REFERENCES contacts (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
