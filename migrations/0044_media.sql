-- Media of a customer (docs/konzept/media.md): uploaded images with a fixed public link
-- /media/<token>/<filename>. Replaces `fotos`; that table stays for the way back to the previous image, and the
-- program copies its rows over (`Store::adopt_photos`). Only adds.
CREATE TABLE media (
    id                        BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    customer_id               BIGINT UNSIGNED NOT NULL,
    token                     CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
    filename                  VARCHAR(100) NOT NULL,
    mime                      VARCHAR(40) NOT NULL,
    width                     INT UNSIGNED NOT NULL,
    height                    INT UNSIGNED NOT NULL,
    original_bytes            INT UNSIGNED NOT NULL,
    first_frame_only          BOOLEAN NOT NULL DEFAULT FALSE,
    alt_text                  VARCHAR(300) NOT NULL DEFAULT '',
    -- Where the bytes are; only 'db' so far, the link stays the same for another storage.
    storage                   VARCHAR(8) NOT NULL DEFAULT 'db',
    data                      MEDIUMBLOB NOT NULL,
    created_at                DATETIME(3) NOT NULL,
    -- At most one previous version, kept 30 days after a replace.
    previous_mime             VARCHAR(40) NULL,
    previous_width            INT UNSIGNED NULL,
    previous_height           INT UNSIGNED NULL,
    previous_original_bytes   INT UNSIGNED NULL,
    previous_first_frame_only BOOLEAN NULL,
    previous_data             MEDIUMBLOB NULL,
    replaced_at               DATETIME(3) NULL,
    UNIQUE KEY media_token (token),
    KEY media_customer (customer_id, created_at),
    CONSTRAINT media_customer_fk FOREIGN KEY (customer_id) REFERENCES mandanten (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
