-- People: who they are, how they get in, and what they have chosen for themselves.

CREATE TABLE users (
    id           INT                     NOT NULL AUTO_INCREMENT PRIMARY KEY,
    name         VARCHAR(25)             NOT NULL,
    rank_id      INT                     NOT NULL,
    figure       VARCHAR(256)            NOT NULL,
    gender       ENUM ('male', 'female') NOT NULL,
    motto        VARCHAR(127)            NOT NULL DEFAULT '',
    is_online    BOOLEAN                 NOT NULL DEFAULT FALSE,
    joined_at    DATETIME                NOT NULL,
    last_seen_at DATETIME                NULL,
    UNIQUE KEY (name),
    KEY (rank_id),
    KEY (last_seen_at),
    FOREIGN KEY (rank_id) REFERENCES ranks (id)
);

-- What somebody signs in with. The website writes it, and nothing that is shown to others is in it.
CREATE TABLE user_logins (
    user_id            INT          NOT NULL PRIMARY KEY,
    password           VARCHAR(255) NOT NULL,
    email              VARCHAR(255) NULL,
    is_email_verified  BOOLEAN      NOT NULL DEFAULT FALSE,
    ticket             VARCHAR(256) CHARACTER SET ascii COLLATE ascii_bin NULL,
    ticket_expires_at  DATETIME     NULL,
    registered_address VARCHAR(45)  NOT NULL DEFAULT '',
    last_address       VARCHAR(45)  NOT NULL DEFAULT '',
    last_machine       VARCHAR(64)  NOT NULL DEFAULT '',
    last_login_at      DATETIME     NULL,
    UNIQUE KEY (ticket),
    KEY (email),
    KEY (last_address),
    KEY (last_machine),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

-- What the hotel keeps somebody from doing, or lets them do.
CREATE TABLE user_restrictions (
    user_id            INT      NOT NULL PRIMARY KEY,
    may_change_name    BOOLEAN  NOT NULL DEFAULT FALSE,
    may_trade          BOOLEAN  NOT NULL DEFAULT TRUE,
    has_earned_trading BOOLEAN  NOT NULL DEFAULT FALSE,
    is_safety_locked   BOOLEAN  NOT NULL DEFAULT FALSE,
    muted_until        DATETIME NULL,
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_scores (
    user_id               INT NOT NULL PRIMARY KEY,
    achievements          INT NOT NULL DEFAULT 0,
    respects_received     INT NOT NULL DEFAULT 0,
    respects_left         INT NOT NULL DEFAULT 3,
    pet_respects_left     INT NOT NULL DEFAULT 3,
    respect_refills_left  INT NOT NULL DEFAULT 0,
    KEY (achievements),
    KEY (respects_received),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_preferences (
    user_id                 INT         NOT NULL PRIMARY KEY,
    volume_system           TINYINT     NOT NULL DEFAULT 100,
    volume_furniture        TINYINT     NOT NULL DEFAULT 100,
    volume_music            TINYINT     NOT NULL DEFAULT 100,
    volume_soundboard       TINYINT     NOT NULL DEFAULT 80,
    volume_wired            TINYINT     NOT NULL DEFAULT 100,
    hides_online            BOOLEAN     NOT NULL DEFAULT FALSE,
    hides_profile           BOOLEAN     NOT NULL DEFAULT FALSE,
    blocks_following        BOOLEAN     NOT NULL DEFAULT FALSE,
    blocks_friend_requests  BOOLEAN     NOT NULL DEFAULT FALSE,
    blocks_room_invites     BOOLEAN     NOT NULL DEFAULT FALSE,
    blocks_alerts           BOOLEAN     NOT NULL DEFAULT FALSE,
    ignores_bots            BOOLEAN     NOT NULL DEFAULT FALSE,
    ignores_pets            BOOLEAN     NOT NULL DEFAULT FALSE,
    ignores_wired           BOOLEAN     NOT NULL DEFAULT FALSE,
    online_notices          INT         NOT NULL DEFAULT 0,
    chat_bubble             INT         NOT NULL DEFAULT 0,
    chat_mode               INT         NOT NULL DEFAULT 0,
    chat_width              INT         NOT NULL DEFAULT 1,
    chat_speed              INT         NOT NULL DEFAULT 1,
    chat_text_size          TINYINT     NULL,
    has_old_chat            BOOLEAN     NOT NULL DEFAULT FALSE,
    has_still_camera        BOOLEAN     NOT NULL DEFAULT FALSE,
    has_seen_tour           BOOLEAN     NOT NULL DEFAULT FALSE,
    ui_flags                INT         NOT NULL DEFAULT 1,
    wired_menu              VARCHAR(64) NOT NULL DEFAULT '',
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_subscriptions (
    id        INT         NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id   INT         NOT NULL,
    kind      VARCHAR(64) NOT NULL,
    starts_at DATETIME    NOT NULL,
    ends_at   DATETIME    NOT NULL,
    is_active BOOLEAN     NOT NULL DEFAULT TRUE,
    KEY (user_id, kind, ends_at),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

-- Icons somebody can wear by their name. `is_worn` is empty on those they do not, so the key lets them
-- wear one at most. It is the same for prefixes.
CREATE TABLE user_icons (
    user_id INT         NOT NULL,
    icon    VARCHAR(50) NOT NULL,
    is_worn BOOLEAN     NULL,
    PRIMARY KEY (user_id, icon),
    UNIQUE KEY (user_id, is_worn),
    CHECK (is_worn),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_prefixes (
    id      INT          NOT NULL AUTO_INCREMENT PRIMARY KEY,
    user_id INT          NOT NULL,
    title   VARCHAR(100) NOT NULL DEFAULT '',
    text    VARCHAR(50)  NOT NULL,
    colour  VARCHAR(255) NOT NULL DEFAULT '#FFFFFF',
    icon    VARCHAR(50)  NOT NULL DEFAULT '',
    effect  VARCHAR(50)  NOT NULL DEFAULT '',
    font    VARCHAR(50)  NOT NULL DEFAULT '',
    is_own  BOOLEAN      NOT NULL DEFAULT TRUE,
    is_worn BOOLEAN      NULL,
    UNIQUE KEY (user_id, is_worn),
    CHECK (is_worn),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);

-- Each side of a friendship has a row of its own, for what the other is to them.
CREATE TABLE user_friends (
    user_id   INT      NOT NULL,
    friend_id INT      NOT NULL,
    relation  INT      NOT NULL DEFAULT 0,
    since     DATETIME NOT NULL,
    PRIMARY KEY (user_id, friend_id),
    KEY (friend_id),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (friend_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_ignores (
    user_id    INT NOT NULL,
    ignored_id INT NOT NULL,
    PRIMARY KEY (user_id, ignored_id),
    KEY (ignored_id),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (ignored_id) REFERENCES users (id) ON DELETE CASCADE
);

CREATE TABLE user_blocks (
    user_id    INT NOT NULL,
    blocked_id INT NOT NULL,
    PRIMARY KEY (user_id, blocked_id),
    KEY (blocked_id),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (blocked_id) REFERENCES users (id) ON DELETE CASCADE
);
