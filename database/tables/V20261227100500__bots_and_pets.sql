-- Those who live in rooms and are nobody.

CREATE TABLE bots (
    id          INT                     NOT NULL AUTO_INCREMENT PRIMARY KEY,
    owner_id    INT                     NOT NULL,
    room_id     INT                     NULL,
    x           SMALLINT                NULL,
    y           SMALLINT                NULL,
    z           DECIMAL(10, 6)          NULL,
    facing      TINYINT                 NULL,
    kind        VARCHAR(32)             NOT NULL DEFAULT 'generic',
    name        VARCHAR(25)             NOT NULL,
    motto       VARCHAR(100)            NOT NULL DEFAULT '',
    figure      VARCHAR(500)            NOT NULL,
    gender      ENUM ('male', 'female') NOT NULL,
    dance       TINYINT                 NOT NULL DEFAULT 0,
    effect      INT                     NOT NULL DEFAULT 0,
    bubble      INT                     NULL,
    roams       BOOLEAN                 NOT NULL DEFAULT FALSE,
    speaks      BOOLEAN                 NOT NULL DEFAULT TRUE,
    is_shuffled BOOLEAN                 NOT NULL DEFAULT TRUE,
    pause       INT                     NOT NULL DEFAULT 5,
    KEY (room_id),
    KEY (owner_id, room_id),
    CONSTRAINT bot_is_somewhere CHECK (
        (room_id IS NULL) = (x IS NULL) AND (room_id IS NULL) = (y IS NULL)
        AND (room_id IS NULL) = (z IS NULL) AND (room_id IS NULL) = (facing IS NULL)),
    FOREIGN KEY (owner_id) REFERENCES users (id),
    FOREIGN KEY (room_id) REFERENCES rooms (id)
);

CREATE TABLE bot_lines (
    bot_id   INT          NOT NULL,
    position SMALLINT     NOT NULL,
    text     VARCHAR(512) NOT NULL,
    PRIMARY KEY (bot_id, position),
    FOREIGN KEY (bot_id) REFERENCES bots (id) ON DELETE CASCADE
);

-- What barkeepers hand to people, by each word it can be asked for with.
CREATE TABLE bot_drinks (
    word      VARCHAR(128) NOT NULL PRIMARY KEY,
    hand_item INT          NOT NULL
);

CREATE TABLE pet_kinds (
    id   INT         NOT NULL PRIMARY KEY,
    name VARCHAR(32) NOT NULL
);

-- What pets of a kind are seen doing by themselves: when they are happy, when they are tired, and at
-- any time.
CREATE TABLE pet_gestures (
    kind_id  INT                              NOT NULL,
    mood     ENUM ('happy', 'tired', 'any')   NOT NULL,
    position TINYINT                          NOT NULL,
    gesture  VARCHAR(16)                      NOT NULL,
    PRIMARY KEY (kind_id, mood, position),
    FOREIGN KEY (kind_id) REFERENCES pet_kinds (id) ON DELETE CASCADE
);

CREATE TABLE pet_tricks (
    id         INT         NOT NULL PRIMARY KEY,
    word       VARCHAR(15) NOT NULL,
    level      INT         NOT NULL,
    experience INT         NOT NULL DEFAULT 5,
    happiness  INT         NOT NULL DEFAULT 0,
    energy     INT         NOT NULL DEFAULT 0
);

CREATE TABLE pet_kind_tricks (
    kind_id  INT NOT NULL,
    trick_id INT NOT NULL,
    PRIMARY KEY (kind_id, trick_id),
    KEY (trick_id),
    FOREIGN KEY (kind_id) REFERENCES pet_kinds (id) ON DELETE CASCADE,
    FOREIGN KEY (trick_id) REFERENCES pet_tricks (id) ON DELETE CASCADE
);

-- The bowls, nests and toys pets of a kind have a use for.
CREATE TABLE pet_kind_articles (
    kind_id    INT NOT NULL,
    article_id INT NOT NULL,
    PRIMARY KEY (kind_id, article_id),
    KEY (article_id),
    FOREIGN KEY (kind_id) REFERENCES pet_kinds (id) ON DELETE CASCADE,
    FOREIGN KEY (article_id) REFERENCES articles (id) ON DELETE CASCADE
);

-- What pets say, and when. One without a kind is for them all.
CREATE TABLE pet_lines (
    id       INT          NOT NULL AUTO_INCREMENT PRIMARY KEY,
    kind_id  INT          NULL,
    occasion VARCHAR(32)  NOT NULL,
    text     VARCHAR(100) NOT NULL,
    KEY (kind_id, occasion),
    FOREIGN KEY (kind_id) REFERENCES pet_kinds (id) ON DELETE CASCADE
);

CREATE TABLE pets (
    id                INT            NOT NULL AUTO_INCREMENT PRIMARY KEY,
    owner_id          INT            NOT NULL,
    room_id           INT            NULL,
    x                 SMALLINT       NULL,
    y                 SMALLINT       NULL,
    z                 DECIMAL(10, 6) NULL,
    facing            TINYINT        NULL,
    kind_id           INT            NOT NULL,
    breed             INT            NOT NULL,
    colour            CHAR(6)        NOT NULL,
    name              VARCHAR(15)    NOT NULL,
    born_at           DATETIME       NOT NULL,
    experience        INT            NOT NULL DEFAULT 0,
    happiness         INT            NOT NULL DEFAULT 100,
    energy            INT            NOT NULL DEFAULT 100,
    hunger            INT            NOT NULL DEFAULT 0,
    thirst            INT            NOT NULL DEFAULT 0,
    respects          INT            NOT NULL DEFAULT 0,
    hair              INT            NULL,
    hair_colour       INT            NOT NULL DEFAULT 0,
    is_saddled        BOOLEAN        NOT NULL DEFAULT FALSE,
    saddle_article_id INT            NULL,
    is_for_all_riders BOOLEAN        NOT NULL DEFAULT FALSE,
    parts             VARCHAR(80)    NOT NULL DEFAULT '',
    KEY (room_id),
    KEY (owner_id, room_id),
    KEY (kind_id),
    KEY (saddle_article_id),
    CONSTRAINT pet_is_somewhere CHECK (
        (room_id IS NULL) = (x IS NULL) AND (room_id IS NULL) = (y IS NULL)
        AND (room_id IS NULL) = (z IS NULL) AND (room_id IS NULL) = (facing IS NULL)),
    FOREIGN KEY (owner_id) REFERENCES users (id),
    FOREIGN KEY (room_id) REFERENCES rooms (id),
    FOREIGN KEY (kind_id) REFERENCES pet_kinds (id),
    FOREIGN KEY (saddle_article_id) REFERENCES articles (id) ON DELETE SET NULL
);
