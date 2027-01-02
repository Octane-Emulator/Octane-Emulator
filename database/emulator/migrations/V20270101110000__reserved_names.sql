-- Names that people had before and that nobody else can take, as in Habbo: otherwise whoever takes the old name of
-- somebody who changed theirs can pose as them. Off until users.name_change.reserved_names says how many are kept.
CREATE TABLE IF NOT EXISTS `users_reserved_names` (
    `id` INT NOT NULL AUTO_INCREMENT,
    `user_id` INT NOT NULL,
    `name` VARCHAR(32) NOT NULL,
    `reserved_at` INT NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `uk_users_reserved_names_name` (`name`),
    KEY `idx_users_reserved_names_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

INSERT INTO `emulator_settings` (`key`, `value`, `comment`) VALUES
    ('users.name_change.reserved_names', '0', 'Users: how many of their old names stay reserved for a player after a name change (0 lets others take them).')
ON DUPLICATE KEY UPDATE `comment` = VALUES(`comment`);
