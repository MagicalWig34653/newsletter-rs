-- Rechte je Newsletter, Rest aus Konzept Mehrfach-Newsletter Abschnitt 5: die vorhandenen Gruppen bekommen die
-- neuen Rechte (Muster von `mailserver.verwalten`). Nur Hinzufügen: das vorige Abbild läuft weiter.
INSERT IGNORE INTO user_group_rights (group_id, `right`)
  SELECT id, 'newsletter.bearbeiten' FROM user_groups WHERE name IN ('Verwaltung', 'Adresspflege');
INSERT IGNORE INTO user_group_rights (group_id, `right`)
  SELECT id, 'newsletter.verwalten' FROM user_groups WHERE name = 'Verwaltung';
