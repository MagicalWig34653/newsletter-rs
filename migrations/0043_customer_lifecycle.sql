-- Deactivating and deleting a customer (docs/konzept/customers-users.md, part A). Additive only: the previous image
-- keeps running after a rollback (it ignores the deactivation, so deactivated customers are active there).
ALTER TABLE mandanten
    ADD COLUMN archived_at DATETIME(3) NULL,
    ADD COLUMN archived_by VARCHAR(100) NULL;

-- What is left of a deleted customer: its address key and hosts, so links in old mails say that nothing comes any
-- more, and a new customer never takes over the address.
CREATE TABLE deleted_customers (
    customer_key VARCHAR(40) NOT NULL PRIMARY KEY,
    deleted_at DATETIME(3) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE deleted_customer_hosts (
    host VARCHAR(253) CHARACTER SET ascii NOT NULL PRIMARY KEY,
    customer_key VARCHAR(40) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Code by email that the assistant needs before it deletes a customer.
CREATE TABLE customer_delete_codes (
    customer_id BIGINT UNSIGNED NOT NULL PRIMARY KEY,
    user_id BIGINT UNSIGNED NULL,
    code_hash CHAR(64) NOT NULL,
    expires_at DATETIME(3) NOT NULL,
    fails INT UNSIGNED NOT NULL DEFAULT 0
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
