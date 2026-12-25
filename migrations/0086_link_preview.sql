-- Card 6E3E358F: title, description and image of the link preview (OpenGraph) per newsletter. Additive only.
ALTER TABLE mandanten
  ADD COLUMN share_title VARCHAR(100) NULL,
  ADD COLUMN share_description VARCHAR(200) NULL,
  ADD COLUMN share_media_id BIGINT UNSIGNED NULL,
  ADD CONSTRAINT mandanten_share_media_fk FOREIGN KEY (share_media_id) REFERENCES media (id) ON DELETE SET NULL;
