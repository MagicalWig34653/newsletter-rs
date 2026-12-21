-- Storage layer for media (card C239C2E6): the size of a medium no longer comes from its bytes, so another storage
-- (S3 later) can hold them without a change of link. The bytes stay in `data` and `previous_data` for the storage
-- "db"; a storage that keeps them elsewhere leaves those columns empty. Only adds (an older image ignores the new
-- columns and writes its bytes as before).
ALTER TABLE media
    ADD COLUMN bytes INT UNSIGNED NOT NULL DEFAULT 0 AFTER mime,
    ADD COLUMN previous_bytes INT UNSIGNED NULL AFTER previous_mime,
    MODIFY COLUMN data MEDIUMBLOB NULL;
UPDATE media SET bytes = COALESCE(LENGTH(data), 0), previous_bytes = LENGTH(previous_data);
