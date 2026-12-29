-- Former addresses of a newsletter's public pages (card 088F4FEA): every address it ever had before the current one
-- (mandanten.kennung) keeps leading to it, so links in mails that are already out never break. Additive: the previous
-- image ignores the table. On deletion the entries move to deleted_customers, which blocks them for good.
CREATE TABLE former_customer_slugs (
    slug        VARCHAR(40) NOT NULL PRIMARY KEY,
    mandant_id  BIGINT UNSIGNED NOT NULL,
    CONSTRAINT former_customer_slugs_mandant FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
