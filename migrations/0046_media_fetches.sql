-- Fetches per medium and day (card 18296090). Counted when a link is delivered; nothing about who fetched:
-- no address, no agent, only the day, the number and the time of the last fetch. Only adds: an older image
-- ignores the table.
CREATE TABLE media_fetches (
    media_id BIGINT UNSIGNED NOT NULL,
    day      DATE NOT NULL,
    fetches  INT UNSIGNED NOT NULL DEFAULT 0,
    last_at  DATETIME(3) NOT NULL,
    PRIMARY KEY (media_id, day),
    CONSTRAINT media_fetches_media FOREIGN KEY (media_id) REFERENCES media (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
