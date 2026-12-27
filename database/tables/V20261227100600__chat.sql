-- Speech bubbles, and the words the hotel, its rooms and its people do not want to read.

CREATE TABLE chat_bubbles (
    id         INT          NOT NULL PRIMARY KEY,
    name       VARCHAR(100) NOT NULL DEFAULT '',
    permission VARCHAR(64)  NULL,
    is_sold    BOOLEAN      NOT NULL DEFAULT FALSE,
    KEY (permission),
    FOREIGN KEY (permission) REFERENCES permissions (name) ON DELETE SET NULL ON UPDATE CASCADE
);

CREATE TABLE user_bubbles (
    user_id     INT      NOT NULL,
    bubble_id   INT      NOT NULL,
    received_at DATETIME NULL,
    PRIMARY KEY (user_id, bubble_id),
    KEY (bubble_id),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE,
    FOREIGN KEY (bubble_id) REFERENCES chat_bubbles (id) ON DELETE CASCADE
);

CREATE TABLE filtered_words (
    word            VARCHAR(255) NOT NULL PRIMARY KEY,
    replacement     VARCHAR(16)  NOT NULL DEFAULT '',
    hides           BOOLEAN      NOT NULL DEFAULT FALSE,
    is_reported     BOOLEAN      NOT NULL DEFAULT FALSE,
    is_for_prefixes BOOLEAN      NOT NULL DEFAULT FALSE
);

CREATE TABLE room_filtered_words (
    room_id INT         NOT NULL,
    word    VARCHAR(25) NOT NULL,
    PRIMARY KEY (room_id, word),
    FOREIGN KEY (room_id) REFERENCES rooms (id) ON DELETE CASCADE
);

CREATE TABLE user_filtered_words (
    user_id INT         NOT NULL,
    word    VARCHAR(64) NOT NULL,
    PRIMARY KEY (user_id, word),
    FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE
);
