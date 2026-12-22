-- Roles and access (card D3818C8E, docs/konzept/newsletter-list.md): a role is a set of rights, defined once. A
-- person holds a role for one newsletter or one newsletter group. Additive: the old tables of rights groups stay
-- untouched, so the previous image keeps running with the rights as of the conversion day.
CREATE TABLE roles (
    id          BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name        VARCHAR(100) NOT NULL,
    description VARCHAR(255) NOT NULL DEFAULT '',
    UNIQUE KEY roles_name (name)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

CREATE TABLE role_rights (
    role_id BIGINT UNSIGNED NOT NULL,
    `right` VARCHAR(64) NOT NULL,
    PRIMARY KEY (role_id, `right`),
    CONSTRAINT role_rights_role FOREIGN KEY (role_id) REFERENCES roles (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Exactly one of newsletter_id and newsletter_group_id is set (checked by the program; MariaDB refuses a CHECK on
-- columns with a cascading foreign key).
CREATE TABLE access_grants (
    id                  BIGINT UNSIGNED NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id             BIGINT UNSIGNED NOT NULL,
    role_id             BIGINT UNSIGNED NOT NULL,
    newsletter_id       BIGINT UNSIGNED NULL,
    newsletter_group_id BIGINT UNSIGNED NULL,
    UNIQUE KEY access_grants_newsletter (user_id, role_id, newsletter_id),
    UNIQUE KEY access_grants_group (user_id, role_id, newsletter_group_id),
    CONSTRAINT access_grants_user FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    CONSTRAINT access_grants_role FOREIGN KEY (role_id) REFERENCES roles (id),
    CONSTRAINT access_grants_to_newsletter FOREIGN KEY (newsletter_id) REFERENCES mandanten (id) ON DELETE CASCADE,
    CONSTRAINT access_grants_to_group FOREIGN KEY (newsletter_group_id)
        REFERENCES newsletter_groups (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Every grant as it applies to a newsletter right now: its own, and those of the group it is in. Leaving a group
-- ends that access at once; a newsletter added later is covered.
CREATE VIEW newsletter_access AS
    SELECT g.user_id, g.newsletter_id, g.role_id, CAST(NULL AS UNSIGNED) AS newsletter_group_id
    FROM access_grants g WHERE g.newsletter_id IS NOT NULL
    UNION ALL
    SELECT g.user_id, m.id, g.role_id, g.newsletter_group_id
    FROM access_grants g JOIN mandanten m ON m.newsletter_group_id = g.newsletter_group_id;

-- Set once when the rights groups of the previous version have been turned into roles.
CREATE TABLE access_conversion (
    id      TINYINT UNSIGNED NOT NULL PRIMARY KEY,
    done_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4;

-- Who is listed as a person of a newsletter: members and everybody with access (also only through its group).
CREATE VIEW newsletter_members AS
    SELECT user_id, mandant_id AS newsletter_id FROM mandant_mitglieder
    UNION
    SELECT user_id, newsletter_id FROM newsletter_access;
