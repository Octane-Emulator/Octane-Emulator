-- Bans, and what is written down in case somebody asks. A log outlives the room it is about.

-- `kind` says what of a user is banned: them, where they come from, their machine, or all of it.
CREATE TABLE bans (
    id        INT                                        NOT NULL AUTO_INCREMENT PRIMARY KEY,
    kind      ENUM ('user', 'address', 'machine', 'all') NOT NULL,
    user_id   INT                                        NOT NULL,
    address   VARCHAR(45)                                NULL,
    machine   VARCHAR(255)                               NULL,
    reason    VARCHAR(200)                               NOT NULL DEFAULT '',
    banned_by INT                                        NULL,
    banned_at DATETIME                                   NOT NULL,
    ends_at   DATETIME                                   NOT NULL,
    KEY (user_id, ends_at),
    KEY (address, ends_at),
    KEY (machine, ends_at),
    KEY (banned_by),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (banned_by) REFERENCES users (id) ON DELETE SET NULL
);

CREATE TABLE log_visits (
    id         BIGINT   NOT NULL AUTO_INCREMENT PRIMARY KEY,
    room_id    INT      NULL,
    user_id    INT      NOT NULL,
    entered_at DATETIME NOT NULL,
    left_at    DATETIME NULL,
    KEY (room_id, entered_at),
    KEY (user_id, entered_at),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE SET NULL,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

-- `listener_id` is whom something was whispered to.
CREATE TABLE log_chat (
    id          BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    room_id     INT          NULL,
    speaker_id  INT          NOT NULL,
    listener_id INT          NULL,
    text        VARCHAR(255) NOT NULL,
    said_at     DATETIME     NOT NULL,
    KEY (room_id, said_at),
    KEY (speaker_id, said_at),
    KEY (listener_id),
    KEY (said_at),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE SET NULL,
    FOREIGN KEY (speaker_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (listener_id) REFERENCES users (id) ON DELETE SET NULL
);

CREATE TABLE log_commands (
    id         BIGINT       NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id    INT          NOT NULL,
    command    VARCHAR(256) NOT NULL,
    arguments  VARCHAR(256) NOT NULL DEFAULT '',
    has_worked BOOLEAN      NOT NULL,
    typed_at   DATETIME     NOT NULL,
    KEY (user_id, typed_at),
    KEY (command),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);
