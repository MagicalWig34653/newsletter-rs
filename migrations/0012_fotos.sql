-- Fotos aus dem Chat (Stufe 2): verkleinert, als JPEG ohne Exif-Daten. Öffentlich unter /fotos/<token>.jpg;
-- der Token ist zufällig (32 Byte), damit sich Fotos nicht durchzählen lassen. Unbenutzte Fotos löscht das
-- Programm nach 7 Tagen, Fotos in Newslettern bleiben.
CREATE TABLE fotos (
    id         BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    token      CHAR(43) NOT NULL,
    breite     INT UNSIGNED NOT NULL,
    hoehe      INT UNSIGNED NOT NULL,
    daten      MEDIUMBLOB NOT NULL,
    created_at DATETIME(3) NOT NULL,
    UNIQUE KEY fotos_token (token),
    KEY fotos_created (created_at)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
