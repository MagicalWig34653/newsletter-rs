-- Card 7E4452B8: a filter of a list saved under a name, for one person or for everyone of the newsletter.
-- Only adds; deleting the newsletter or the person takes the views along.
CREATE TABLE saved_views (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    customer_id BIGINT UNSIGNED NOT NULL,
    `list`      VARCHAR(40) NOT NULL,
    name        VARCHAR(80) NOT NULL,
    `filter`    TEXT NOT NULL,
    owner_id    BIGINT UNSIGNED NULL,
    shared      BOOLEAN NOT NULL DEFAULT FALSE,
    created_at  DATETIME(3) NOT NULL,
    updated_at  DATETIME(3) NOT NULL,
    KEY saved_views_of_list (customer_id, `list`),
    CONSTRAINT saved_views_customer_fk FOREIGN KEY (customer_id) REFERENCES mandanten (id) ON DELETE CASCADE,
    CONSTRAINT saved_views_owner_fk FOREIGN KEY (owner_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
