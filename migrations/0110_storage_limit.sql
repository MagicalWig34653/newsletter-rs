-- Storage for the media of a newsletter (card 18296090): images and PDFs, previous versions included.
-- 1 MB = 1,000,000 bytes, as the page "Medien" shows sizes. Additions only; an older image ignores the column.
ALTER TABLE mandanten ADD COLUMN storage_limit_mb INT UNSIGNED NOT NULL DEFAULT 500;
