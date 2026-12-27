-- Guilds, and what people show of themselves, which may be a guild and a room.

-- A guild has one room, and a room one guild at most. Which is whose is said here and nowhere else.
CREATE TABLE guilds (
    id               INT          NOT NULL AUTO_INCREMENT PRIMARY KEY,
    owner_id         INT          NOT NULL,
    room_id          INT          NULL,
    name             VARCHAR(50)  NOT NULL,
    description      VARCHAR(250) NOT NULL DEFAULT '',
    badge            VARCHAR(256) NOT NULL DEFAULT '',
    colour_one       INT          NOT NULL DEFAULT 0,
    colour_two       INT          NOT NULL DEFAULT 0,
    admission        TINYINT      NOT NULL DEFAULT 0,
    members_decorate BOOLEAN      NOT NULL DEFAULT FALSE,
    created_at       DATETIME     NOT NULL,
    UNIQUE KEY (room_id),
    KEY (owner_id),
    KEY (name),
    FOREIGN KEY (owner_id) REFERENCES users (id),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE SET NULL
);

-- The owner of a guild is said by the guild, and is in here too, as one of its members.
CREATE TABLE guild_members (
    guild_id  INT                                             NOT NULL,
    user_id   INT                                             NOT NULL,
    standing  ENUM ('owner', 'admin', 'member', 'applicant', 'barred') NOT NULL,
    joined_at DATETIME                                        NOT NULL,
    PRIMARY KEY (guild_id, user_id),
    KEY (user_id),
    KEY (guild_id, standing),
    FOREIGN KEY (guild_id) REFERENCES guilds (id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_profiles (
    user_id         INT         NOT NULL PRIMARY KEY,
    home_room_id    INT         NULL,
    guild_id        INT         NULL,
    background      INT         NOT NULL DEFAULT 0,
    stand           INT         NOT NULL DEFAULT 0,
    overlay         INT         NOT NULL DEFAULT 0,
    card            INT         NOT NULL DEFAULT 0,
    border          INT         NOT NULL DEFAULT 0,
    avatar_facing   TINYINT     NOT NULL DEFAULT 2,
    avatar_offset_x TINYINT     NOT NULL DEFAULT 0,
    avatar_offset_y TINYINT     NOT NULL DEFAULT 0,
    name_order      VARCHAR(50) NOT NULL DEFAULT 'icon-prefix-name',
    KEY (home_room_id),
    KEY (guild_id),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (home_room_id) REFERENCES rooms (id) ON DELETE SET NULL,
    FOREIGN KEY (guild_id) REFERENCES guilds (id) ON DELETE SET NULL
);
