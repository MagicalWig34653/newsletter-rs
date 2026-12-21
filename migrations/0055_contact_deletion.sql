-- Deleting recipients (card 0DF14C52). Additive only: the previous image ignores the table and the right.

-- Addresses that must not come back after deleting: only a SHA-256 of "<customer>:<address in lower case>", never
-- the address. Each customer (newsletter) keeps its own list.
CREATE TABLE blocked_addresses (
    mandant_id BIGINT UNSIGNED NOT NULL,
    address_hash CHAR(64) CHARACTER SET ascii NOT NULL,
    created_at DATETIME(3) NOT NULL,
    PRIMARY KEY (mandant_id, address_hash),
    CONSTRAINT blocked_addresses_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- The new right goes to the groups that manage groups (the "Verwaltung" of each customer), not to "Adresspflege".
INSERT IGNORE INTO user_group_rights (group_id, `right`)
SELECT group_id, 'kontakte.loeschen' FROM user_group_rights WHERE `right` = 'gruppen.verwalten';
