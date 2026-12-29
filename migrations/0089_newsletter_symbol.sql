-- Symbol of a newsletter on its reader pages (browser tab, home screen): an image from its media. NULL shows a
-- neutral mark with its first letter.
ALTER TABLE mandanten
  ADD COLUMN symbol_media_id BIGINT UNSIGNED NULL,
  ADD CONSTRAINT mandanten_symbol_media_fk FOREIGN KEY (symbol_media_id) REFERENCES media (id) ON DELETE SET NULL;
