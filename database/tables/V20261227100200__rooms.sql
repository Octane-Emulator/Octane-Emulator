-- Rooms, and what people are to them.

-- The plans a room can be built to. `squares` has a line for each row of the floor.
CREATE TABLE room_models (
    name         VARCHAR(100) NOT NULL PRIMARY KEY,
    door_x       SMALLINT     NOT NULL,
    door_y       SMALLINT     NOT NULL,
    door_facing  TINYINT      NOT NULL DEFAULT 2,
    squares      TEXT         NOT NULL,
    is_club_only BOOLEAN      NOT NULL DEFAULT FALSE
);

CREATE TABLE rooms (
    id            INT           NOT NULL AUTO_INCREMENT PRIMARY KEY,
    owner_id      INT           NOT NULL,
    name          VARCHAR(60)   NOT NULL,
    description   VARCHAR(512)  NOT NULL DEFAULT '',
    model         VARCHAR(100)  NOT NULL,
    access        ENUM ('open', 'doorbell', 'password', 'invisible', 'friends') NOT NULL DEFAULT 'open',
    password      VARCHAR(30)   NULL,
    category      INT           NOT NULL DEFAULT 1,
    max_users     SMALLINT      NOT NULL DEFAULT 25,
    score         INT           NOT NULL DEFAULT 0,
    is_public     BOOLEAN       NOT NULL DEFAULT FALSE,
    is_staff_pick BOOLEAN       NOT NULL DEFAULT FALSE,
    created_at    DATETIME      NULL,
    KEY (owner_id),
    KEY (name),
    KEY (model),
    KEY (category),
    KEY (is_public, is_staff_pick),
    FOREIGN KEY (owner_id) REFERENCES users (id),
    FOREIGN KEY (model) REFERENCES room_models (name) ON UPDATE CASCADE
);

-- The plan of a room that has one of its own, which goes before its model's.
CREATE TABLE room_plans (
    room_id     INT      NOT NULL PRIMARY KEY,
    door_x      SMALLINT NOT NULL,
    door_y      SMALLINT NOT NULL,
    door_facing TINYINT  NOT NULL,
    squares     TEXT     NOT NULL,
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

CREATE TABLE room_looks (
    room_id         INT        NOT NULL PRIMARY KEY,
    wallpaper       VARCHAR(5) NULL,
    flooring        VARCHAR(5) NULL,
    landscape       VARCHAR(5) NULL,
    wall_thickness  TINYINT    NOT NULL DEFAULT 0,
    floor_thickness TINYINT    NOT NULL DEFAULT 0,
    wall_height     TINYINT    NULL,
    hides_walls     BOOLEAN    NOT NULL DEFAULT FALSE,
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

-- `sleeps_after` and `leaves_after` are seconds, and empty where the hotel says.
CREATE TABLE room_rules (
    room_id              INT      NOT NULL PRIMARY KEY,
    trade_mode           TINYINT  NOT NULL DEFAULT 2,
    who_mutes            TINYINT  NOT NULL DEFAULT 0,
    who_kicks            TINYINT  NOT NULL DEFAULT 0,
    who_bans             TINYINT  NOT NULL DEFAULT 0,
    allows_pets          BOOLEAN  NOT NULL DEFAULT FALSE,
    allows_pets_to_eat   BOOLEAN  NOT NULL DEFAULT FALSE,
    silences_pets        BOOLEAN  NOT NULL DEFAULT FALSE,
    allows_walkthrough   BOOLEAN  NOT NULL DEFAULT TRUE,
    allows_diagonals     BOOLEAN  NOT NULL DEFAULT TRUE,
    allows_underpass     BOOLEAN  NOT NULL DEFAULT FALSE,
    leaves_by_door       BOOLEAN  NOT NULL DEFAULT TRUE,
    sleeps_after         INT      NULL,
    leaves_after         INT      NULL,
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

CREATE TABLE room_chat (
    room_id    INT     NOT NULL PRIMARY KEY,
    mode       TINYINT NOT NULL DEFAULT 0,
    weight     TINYINT NOT NULL DEFAULT 1,
    speed      TINYINT NOT NULL DEFAULT 1,
    distance   INT     NOT NULL DEFAULT 50,
    protection TINYINT NOT NULL DEFAULT 2,
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

-- Who may look into the wired of a room and set it, by the client's bits. A room that is not here
-- has never been asked.
CREATE TABLE room_wired (
    room_id   INT         NOT NULL PRIMARY KEY,
    who_looks INT         NOT NULL,
    who_sets  INT         NOT NULL,
    timezone  VARCHAR(64) NOT NULL DEFAULT '',
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

CREATE TABLE room_tags (
    room_id  INT          NOT NULL,
    position TINYINT      NOT NULL,
    tag      VARCHAR(100) NOT NULL,
    PRIMARY KEY (room_id, position),
    KEY (tag),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

CREATE TABLE room_rights (
    room_id INT NOT NULL,
    user_id INT NOT NULL,
    PRIMARY KEY (room_id, user_id),
    KEY (user_id),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE room_bans (
    room_id INT      NOT NULL,
    user_id INT      NOT NULL,
    ends_at DATETIME NOT NULL,
    PRIMARY KEY (room_id, user_id),
    KEY (user_id),
    KEY (ends_at),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE room_votes (
    room_id INT NOT NULL,
    user_id INT NOT NULL,
    PRIMARY KEY (room_id, user_id),
    KEY (user_id),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);
