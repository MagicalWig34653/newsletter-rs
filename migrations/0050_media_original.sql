-- What the upload started from, for the before/after line of the upload dialog (concept view M.3): pixel size and
-- format of the file as it was uploaded (turned by Exif). NULL for media from before this column and for a restored
-- previous version. Only adds.
ALTER TABLE media
    ADD COLUMN original_width  INT UNSIGNED NULL AFTER original_bytes,
    ADD COLUMN original_height INT UNSIGNED NULL AFTER original_width,
    ADD COLUMN original_format VARCHAR(8) NULL AFTER original_height;
