-- Card E2A85267: the signup page is a page of "Mails an Leser" (kind `page_signup`). Own heading, intro and button
-- from the former settings fields become the published page of each newsletter, so readers see no change. Adding
-- only: the old columns stay (an older version still reads them), this version no longer does.
INSERT INTO signup_mails (mandant_id, newsletter_id, kind, enabled, subject, body_text, body_html, blocks,
                          published_at, published_by)
SELECT t.mandant_id, t.newsletter_id, 'page_signup', 1,
       COALESCE(t.heading, 'Newsletter'),
       CONCAT(t.intro, '\n\n[Anmeldeformular]\nIhre E-Mail-Adresse\n[ ] Ich möchte den Newsletter von {{customer}} per E-Mail erhalten. Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.\n[', t.button, ']\n'),
       NULL,
       JSON_ARRAY(
           JSON_OBJECT('type', 'text', 'text', t.intro, 'align', 'left'),
           JSON_OBJECT('type', 'form', 'email_label', 'Ihre E-Mail-Adresse', 'email_placeholder', '',
                       'button_label', t.button,
                       'consent_text', 'Ich möchte den Newsletter von {{customer}} per E-Mail erhalten.')),
       UTC_TIMESTAMP(), 'Update'
FROM (
    SELECT n.mandant_id, n.id AS newsletter_id,
           NULLIF(TRIM(COALESCE(IF(c.total > 1, n.ueberschrift, NULL), m.ueberschrift)), '') AS heading,
           COALESCE(NULLIF(TRIM(COALESCE(IF(c.total > 1, n.einleitung, NULL), m.einleitung)), ''),
                    'Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein.') AS intro,
           COALESCE(NULLIF(TRIM(COALESCE(IF(c.total > 1, n.knopf, NULL), m.knopf)), ''), 'Anmelden') AS button,
           COALESCE(NULLIF(TRIM(COALESCE(IF(c.total > 1, n.einleitung, NULL), m.einleitung)), ''),
                    NULLIF(TRIM(COALESCE(IF(c.total > 1, n.knopf, NULL), m.knopf)), '')) AS own_text
    FROM newsletters n
    JOIN mandanten m ON m.id = n.mandant_id
    JOIN (SELECT mandant_id, COUNT(*) AS total FROM newsletters GROUP BY mandant_id) c ON c.mandant_id = n.mandant_id
) t
WHERE t.heading IS NOT NULL OR t.own_text IS NOT NULL;
