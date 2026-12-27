-- Furniture: the articles there are, and the copies people have of them.

CREATE TABLE articles (
    id            INT                    NOT NULL AUTO_INCREMENT PRIMARY KEY,
    sprite        INT                    NOT NULL,
    name          VARCHAR(70)            NOT NULL,
    title         VARCHAR(56)            NOT NULL DEFAULT '',
    mount         ENUM ('floor', 'wall', 'none') NOT NULL,
    width         TINYINT                NOT NULL DEFAULT 1,
    length        TINYINT                NOT NULL DEFAULT 1,
    height        DECIMAL(6, 2)          NOT NULL DEFAULT 0,
    behaviour     VARCHAR(64)            NOT NULL DEFAULT 'default',
    states        INT                    NOT NULL DEFAULT 1,
    details       VARCHAR(256)           NOT NULL DEFAULT '',
    can_stack     BOOLEAN                NOT NULL DEFAULT TRUE,
    can_walk      BOOLEAN                NOT NULL DEFAULT FALSE,
    can_sit       BOOLEAN                NOT NULL DEFAULT FALSE,
    can_lie       BOOLEAN                NOT NULL DEFAULT FALSE,
    can_gift      BOOLEAN                NOT NULL DEFAULT TRUE,
    can_trade     BOOLEAN                NOT NULL DEFAULT TRUE,
    can_sell      BOOLEAN                NOT NULL DEFAULT FALSE,
    can_recycle   BOOLEAN                NOT NULL DEFAULT FALSE,
    can_group     BOOLEAN                NOT NULL DEFAULT TRUE,
    KEY (sprite),
    KEY (name),
    KEY (behaviour)
);

-- How high an article is in each of its states, where that differs.
CREATE TABLE article_heights (
    article_id INT           NOT NULL,
    state      TINYINT       NOT NULL,
    height     DECIMAL(6, 2) NOT NULL,
    PRIMARY KEY (article_id, state),
    FOREIGN KEY (article_id) REFERENCES articles (id) ON DELETE CASCADE
);

-- A copy lies on the floor, hangs on a wall, or is in no room and so has no place either.
CREATE TABLE items (
    id               INT            NOT NULL AUTO_INCREMENT PRIMARY KEY,
    article_id       INT            NOT NULL,
    owner_id         INT            NOT NULL,
    room_id          INT            NULL,
    x                SMALLINT       NULL,
    y                SMALLINT       NULL,
    z                DECIMAL(10, 6) NULL,
    facing           TINYINT        NULL,
    wall_place       VARCHAR(40)    NULL,
    state            VARCHAR(1024)  NOT NULL DEFAULT '',
    allows_underpass BOOLEAN        NOT NULL DEFAULT FALSE,
    is_club_loan     BOOLEAN        NOT NULL DEFAULT FALSE,
    limited_number   INT            NULL,
    limited_to       INT            NULL,
    rented_until     DATETIME       NULL,
    KEY (room_id),
    KEY (owner_id, room_id),
    KEY (article_id),
    CONSTRAINT item_is_in_one_place CHECK (
        (room_id IS NULL AND x IS NULL AND y IS NULL AND z IS NULL AND facing IS NULL AND wall_place IS NULL)
        OR (room_id IS NOT NULL AND wall_place IS NULL
            AND x IS NOT NULL AND y IS NOT NULL AND z IS NOT NULL AND facing IS NOT NULL)
        OR (room_id IS NOT NULL AND wall_place IS NOT NULL
            AND x IS NULL AND y IS NULL AND z IS NULL AND facing IS NULL)),
    CONSTRAINT item_is_one_of_so_many CHECK ((limited_number IS NULL) = (limited_to IS NULL)),
    FOREIGN KEY (article_id) REFERENCES articles (id),
    FOREIGN KEY (owner_id) REFERENCES users (id),
    FOREIGN KEY (room_id) REFERENCES rooms (id)
);

-- What wired boxes are set to. One that nobody has set is not here.
CREATE TABLE item_wired (
    item_id INT  NOT NULL PRIMARY KEY,
    setup   TEXT NOT NULL,
    FOREIGN KEY (item_id) REFERENCES items (id) ON DELETE CASCADE
);
