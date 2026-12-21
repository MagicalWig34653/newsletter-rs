-- Card C9C4F5F2: AI help in the mail editor. How often a person used it on a day (Berlin time), for the daily limit.
-- Only counts; no content of any request is stored. `user_id` 0 is the local test assistant without a person.
CREATE TABLE ai_usage (
    user_id BIGINT UNSIGNED NOT NULL,
    day     DATE NOT NULL,
    uses    INT UNSIGNED NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, day)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
