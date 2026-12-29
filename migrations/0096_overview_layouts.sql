-- Card 09E7441E: each person arranges their own overview per newsletter. No row means the standard arrangement.
-- `layout` is a JSON list of {"id": tile, "size": "s" | "m" | "l"} in display order. Expand only.
CREATE TABLE overview_layouts (
    user_id    BIGINT UNSIGNED NOT NULL,
    mandant_id BIGINT UNSIGNED NOT NULL,
    layout     TEXT NOT NULL,
    updated_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) ON UPDATE CURRENT_TIMESTAMP(3),
    PRIMARY KEY (user_id, mandant_id),
    CONSTRAINT overview_layouts_user_fk FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT overview_layouts_newsletter_fk FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
