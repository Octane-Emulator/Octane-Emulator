-- How the hotel is set up, and who may do what in it.

CREATE TABLE settings (
    name    VARCHAR(100)  NOT NULL PRIMARY KEY,
    value   VARCHAR(512)  NOT NULL,
    meaning VARCHAR(1024) NOT NULL DEFAULT ''
);

CREATE TABLE texts (
    name  VARCHAR(100)  NOT NULL PRIMARY KEY,
    value VARCHAR(4096) NOT NULL
);

CREATE TABLE ranks (
    id            INT         NOT NULL PRIMARY KEY,
    name          VARCHAR(25) NOT NULL,
    level         INT         NOT NULL,
    badge         VARCHAR(12) NOT NULL DEFAULT '',
    prefix        VARCHAR(5)  NOT NULL DEFAULT '',
    prefix_colour VARCHAR(7)  NOT NULL DEFAULT '',
    logs_commands BOOLEAN     NOT NULL DEFAULT FALSE
);

CREATE TABLE permissions (
    name    VARCHAR(64)   NOT NULL PRIMARY KEY,
    meaning VARCHAR(1024) NOT NULL DEFAULT ''
);

-- What a rank may do. What is not here it may not.
CREATE TABLE rank_permissions (
    rank_id    INT                             NOT NULL,
    permission VARCHAR(64)                     NOT NULL,
    extent     ENUM ('everywhere', 'own_rooms') NOT NULL DEFAULT 'everywhere',
    PRIMARY KEY (rank_id, permission),
    KEY (permission),
    FOREIGN KEY (rank_id) REFERENCES ranks (id) ON DELETE CASCADE,
    FOREIGN KEY (permission) REFERENCES permissions (name) ON DELETE CASCADE ON UPDATE CASCADE
);

-- Effects not everybody may wear, and the lowest rank that may.
CREATE TABLE rank_effects (
    effect  INT NOT NULL PRIMARY KEY,
    rank_id INT NOT NULL,
    KEY (rank_id),
    FOREIGN KEY (rank_id) REFERENCES ranks (id) ON DELETE CASCADE
);
