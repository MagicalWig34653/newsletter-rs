-- Card 40418E4C: a draft saved as a template. A template belongs to one newsletter and holds what a draft holds
-- (blocks or pasted HTML, text version) without recipients; the subject is optional. Only adds; deleting the
-- newsletter or the customer takes its templates along.
CREATE TABLE mail_templates (
    id            BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    mandant_id    BIGINT UNSIGNED NOT NULL,
    newsletter_id BIGINT UNSIGNED NOT NULL,
    name          VARCHAR(120) NOT NULL,
    subject       VARCHAR(255) NULL,
    body_text     MEDIUMTEXT NOT NULL,
    body_html     MEDIUMTEXT NULL,
    blocks        LONGTEXT NULL,
    text_manual   BOOLEAN NOT NULL DEFAULT TRUE,
    created_at    DATETIME(3) NOT NULL,
    updated_at    DATETIME(3) NOT NULL,
    UNIQUE KEY mail_templates_name (newsletter_id, name),
    CONSTRAINT mail_templates_customer_fk FOREIGN KEY (mandant_id) REFERENCES mandanten (id) ON DELETE CASCADE,
    CONSTRAINT mail_templates_newsletter_fk FOREIGN KEY (newsletter_id) REFERENCES newsletters (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;
