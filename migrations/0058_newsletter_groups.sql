-- Newsletter groups (card 3BAF0BDA, step 1): one level, a name only. Only the operator creates them and puts
-- newsletters in. A newsletter is in at most one group; deleting a group leaves its newsletters where they are.
-- Additive: an older program ignores the table and the column.
CREATE TABLE newsletter_groups (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name       VARCHAR(100) NOT NULL,
    created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    UNIQUE KEY newsletter_groups_name (name)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

ALTER TABLE mandanten
    ADD COLUMN newsletter_group_id BIGINT UNSIGNED NULL,
    ADD CONSTRAINT mandanten_newsletter_group FOREIGN KEY (newsletter_group_id)
        REFERENCES newsletter_groups (id) ON DELETE SET NULL;
