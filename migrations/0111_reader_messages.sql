-- Own wording of the messages of the forms and the bot check (card 7B2A7130). No row: the program's own words.
-- Additions only; an older image ignores the table.
CREATE TABLE reader_messages (
  mandant_id BIGINT UNSIGNED NOT NULL,
  msg_key VARCHAR(40) NOT NULL,
  text VARCHAR(500) NOT NULL,
  updated_at DATETIME(3) NOT NULL,
  updated_by VARCHAR(255) NOT NULL,
  PRIMARY KEY (mandant_id, msg_key),
  CONSTRAINT reader_messages_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
