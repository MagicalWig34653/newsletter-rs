-- HTML-Vorschauen der Verwaltung (Karte 538EB068): in der Datenbank statt im Speicher, damit bei mehreren Repliken
-- jede die Vorschau ausliefern kann. Zeilen gelten 60 Minuten und werden beim nächsten Anfordern entfernt. Nur eine
-- neue Tabelle, damit der vorherige Stand nach einem Rückweg weiterläuft.
CREATE TABLE vorschauen (
    -- Reihenfolge der letzten Anforderung; danach wird je Person verdrängt.
    folge      BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    token      VARCHAR(64) CHARACTER SET ascii COLLATE ascii_bin NOT NULL,
    user_id    BIGINT UNSIGNED NOT NULL,
    html       MEDIUMTEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_nopad_bin NOT NULL,
    expires_at DATETIME(3) NOT NULL,
    UNIQUE KEY vorschauen_token (token),
    KEY vorschauen_person (user_id),
    CONSTRAINT vorschauen_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
