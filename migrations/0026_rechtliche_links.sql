-- Karte 92CD8770: Links zu Datenschutzerklärung und Impressum je Kunde, unter den öffentlichen Seiten.
ALTER TABLE mandanten
    ADD COLUMN datenschutz_url VARCHAR(500) NULL,
    ADD COLUMN impressum_url   VARCHAR(500) NULL;
