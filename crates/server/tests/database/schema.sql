-- The tables the hotel reads and writes, as the emulator's database has them. Structure only.
-- Taken from its own schema and migrations with `mariadb-dump --no-data`; not written by hand.

CREATE TABLE `achievement_resolutions` (
  `item_id` int(11) NOT NULL,
  `achievement_id` int(11) NOT NULL,
  `badge_code` varchar(64) NOT NULL DEFAULT '',
  `completed_at` int(11) NOT NULL DEFAULT 0,
  `ends_at` int(11) NOT NULL DEFAULT 0,
  `started_at` int(11) NOT NULL DEFAULT 0,
  `target_level` int(11) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL,
  PRIMARY KEY (`item_id`),
  KEY `user_achievement` (`user_id`,`achievement_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `achievements` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(64) NOT NULL DEFAULT 'ACH_',
  `category` enum('identity','explore','music','social','games','room_builder','pets','tools','events','other','test','invisible','misc','archive','wired_games') NOT NULL DEFAULT 'identity',
  `level` int(11) NOT NULL DEFAULT 1,
  `reward_amount` int(11) NOT NULL DEFAULT 100,
  `reward_type` int(11) NOT NULL DEFAULT 0,
  `points` int(11) DEFAULT 10,
  `progress_needed` int(11) NOT NULL DEFAULT 1,
  `state` smallint(6) NOT NULL DEFAULT 1,
  `display_method` int(11) NOT NULL DEFAULT 0,
  `subcategory` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`name`,`level`) USING BTREE,
  UNIQUE KEY `id` (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `achievements_talents` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `type` enum('citizenship','helper') NOT NULL DEFAULT 'citizenship',
  `level` int(11) NOT NULL DEFAULT 0,
  `achievement_ids` varchar(100) NOT NULL DEFAULT '',
  `achievement_levels` varchar(100) NOT NULL DEFAULT '',
  `reward_furni` varchar(100) NOT NULL DEFAULT '',
  `reward_perks` varchar(100) NOT NULL DEFAULT '',
  `reward_badges` varchar(100) NOT NULL DEFAULT '',
  `reward_hc_days` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `bans` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `ip` varchar(50) NOT NULL DEFAULT '',
  `machine_id` varchar(255) NOT NULL DEFAULT '',
  `user_staff_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `ban_expire` int(11) NOT NULL DEFAULT 0,
  `ban_reason` varchar(200) NOT NULL DEFAULT '',
  `type` enum('account','ip','machine','super') NOT NULL DEFAULT 'account' COMMENT 'Account is the entry in the users table banned.\nIP is any client that connects with that IP.\nMachine is the computer that logged in.\nSuper is all of the above.',
  `cfh_topic` int(11) NOT NULL DEFAULT -1,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_data` (`user_id`,`ip`,`machine_id`,`ban_expire`,`timestamp`,`ban_reason`) USING BTREE,
  KEY `general` (`id`,`type`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `bot_chat_responses` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `bot_type` varchar(32) NOT NULL,
  `keys` varchar(255) NOT NULL COMMENT 'semicolon-separated trigger words',
  `responses` text NOT NULL COMMENT 'newline-separated replies; bot picks one at random',
  PRIMARY KEY (`id`),
  KEY `bot_type` (`bot_type`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `bot_serves` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `keys` varchar(128) NOT NULL,
  `item` int(11) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `bots` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `name` varchar(25) NOT NULL DEFAULT '',
  `motto` varchar(100) NOT NULL DEFAULT '',
  `figure` varchar(500) NOT NULL DEFAULT '',
  `gender` enum('M','F') NOT NULL DEFAULT 'M',
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` double(10,6) NOT NULL DEFAULT 0.000000,
  `rot` int(11) NOT NULL DEFAULT 0,
  `chat_lines` varchar(5112) NOT NULL DEFAULT '',
  `chat_auto` enum('0','1') NOT NULL DEFAULT '1',
  `chat_random` enum('0','1') NOT NULL DEFAULT '1',
  `chat_delay` int(11) NOT NULL DEFAULT 5,
  `dance` int(11) NOT NULL DEFAULT 0,
  `freeroam` enum('0','1') NOT NULL DEFAULT '0',
  `type` varchar(32) NOT NULL DEFAULT 'generic',
  `effect` int(11) NOT NULL DEFAULT 0,
  `bubble_id` int(11) DEFAULT 31,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `general_data` (`id`,`user_id`,`room_id`,`name`,`motto`,`gender`) USING BTREE,
  KEY `idx_bots_room_id` (`room_id`),
  KEY `idx_bots_user_room` (`user_id`,`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `builders_club_items` (
  `item_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`item_id`),
  KEY `idx_builders_club_items_user_id` (`user_id`),
  KEY `idx_builders_club_items_room_id` (`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `camera_competition_entries` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `submitted_at` int(11) NOT NULL DEFAULT 0,
  `url` varchar(255) NOT NULL DEFAULT '',
  `user_id` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `user_submitted` (`user_id`,`submitted_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `camera_web` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `timestamp` int(11) NOT NULL,
  `url` varchar(128) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=latin1 COLLATE=latin1_swedish_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_clothing` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(75) NOT NULL,
  `setid` varchar(75) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_club_offers` (
  `id` int(11) NOT NULL,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `name` varchar(35) NOT NULL,
  `days` int(11) NOT NULL,
  `credits` int(11) NOT NULL DEFAULT 10,
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `type` enum('HC','VIP','BUILDERS_CLUB','BUILDERS_CLUB_ADDON') NOT NULL DEFAULT 'HC',
  `deal` enum('0','1') NOT NULL DEFAULT '0',
  `giftable` enum('1','0') NOT NULL DEFAULT '0',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_featured_pages` (
  `slot_id` int(11) NOT NULL,
  `image` varchar(70) NOT NULL DEFAULT '',
  `caption` varchar(130) NOT NULL DEFAULT '',
  `type` enum('page_name','page_id','product_name') NOT NULL DEFAULT 'page_name',
  `expire_timestamp` int(11) NOT NULL DEFAULT -1,
  `page_name` varchar(30) NOT NULL DEFAULT '',
  `page_id` int(11) NOT NULL DEFAULT 0,
  `product_name` varchar(40) NOT NULL DEFAULT '',
  PRIMARY KEY (`slot_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_ids` varchar(666) NOT NULL,
  `page_id` int(11) NOT NULL,
  `catalog_name` varchar(100) NOT NULL,
  `cost_credits` int(11) NOT NULL DEFAULT 3,
  `cost_points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0 COMMENT '0 for duckets; 5 for diamonds; and any seasonal/GOTW currencies you have in your emu_settings table.',
  `amount` int(11) NOT NULL DEFAULT 1,
  `limited_stack` int(11) NOT NULL DEFAULT 0 COMMENT 'Change this number to make the item limited.',
  `limited_sells` int(11) NOT NULL DEFAULT 0 COMMENT 'This automatically logs from the emu; do not change it.',
  `order_number` int(11) NOT NULL DEFAULT 1,
  `offer_id` int(11) NOT NULL DEFAULT -1,
  `song_id` int(10) unsigned NOT NULL DEFAULT 0,
  `extradata` varchar(500) NOT NULL DEFAULT '',
  `have_offer` enum('0','1') NOT NULL DEFAULT '1',
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  `rent_days` int(11) NOT NULL DEFAULT 0,
  `habbicon_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `page_id` (`page_id`) USING BTREE,
  KEY `catalog_name` (`catalog_name`) USING BTREE,
  KEY `costs` (`cost_credits`,`cost_points`,`points_type`) USING BTREE,
  CONSTRAINT `fk_catitems_page` FOREIGN KEY (`page_id`) REFERENCES `catalog_pages` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_items_bc` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_ids` varchar(666) NOT NULL,
  `page_id` int(11) NOT NULL,
  `catalog_name` varchar(100) NOT NULL,
  `order_number` int(11) NOT NULL DEFAULT 1,
  `extradata` varchar(500) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_items_limited` (
  `catalog_item_id` int(11) NOT NULL,
  `number` int(11) NOT NULL,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  `item_id` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `catalog_item_id` (`catalog_item_id`,`number`) USING BTREE,
  KEY `user_timestamp_index` (`user_id`,`timestamp`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_pages` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `parent_id` int(11) NOT NULL DEFAULT -1,
  `caption_save` varchar(128) NOT NULL DEFAULT '',
  `caption` varchar(128) NOT NULL,
  `page_layout` enum('default_3x3','club_buy','club_gift','frontpage','spaces','recycler','recycler_info','recycler_prizes','trophies','plasto','marketplace','marketplace_own_items','spaces_new','soundmachine','guilds','guild_furni','info_duckets','info_rentables','info_pets','roomads','single_bundle','sold_ltd_items','badge_display','bots','pets','pets2','pets3','productpage1','room_bundle','recent_purchases','default_3x3_color_grouping','guild_forum','vip_buy','info_loyalty','loyalty_vip_buy','collectibles','petcustomization','frontpage_featured','builders_club_frontpage','builders_club_addons','builders_club_loyalty','root','monkey','niko','mad_money','recolorable_furniture','page_heading') NOT NULL DEFAULT 'default_3x3',
  `icon_color` int(11) NOT NULL DEFAULT 1,
  `icon_image` int(11) NOT NULL DEFAULT 1,
  `min_rank` int(11) NOT NULL DEFAULT 1,
  `order_num` int(11) NOT NULL DEFAULT 1,
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  `catalog_mode` enum('NORMAL','BUILDER','BOTH') NOT NULL DEFAULT 'NORMAL',
  `vip_only` enum('1','0') NOT NULL DEFAULT '0',
  `page_headline` varchar(1024) NOT NULL DEFAULT '',
  `page_teaser` varchar(64) NOT NULL DEFAULT '',
  `page_special` varchar(2048) DEFAULT '' COMMENT 'Gold Bubble: catalog_special_txtbg1 // Speech Bubble: catalog_special_txtbg2 // Place normal text in page_text_teaser',
  `page_text1` mediumtext DEFAULT NULL,
  `page_text2` mediumtext DEFAULT NULL,
  `page_text_details` mediumtext DEFAULT NULL,
  `page_text_teaser` mediumtext DEFAULT NULL,
  `room_id` int(11) DEFAULT 0,
  `includes` varchar(128) NOT NULL DEFAULT '' COMMENT 'Example usage: 1;2;3\r\n This will include page 1, 2 and 3 in the current page.\r\n Note that permissions are only used for the current entry.',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_pages_bc` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `parent_id` int(11) NOT NULL DEFAULT -1,
  `caption` varchar(128) NOT NULL,
  `page_layout` enum('default_3x3','club_buy','club_gift','frontpage','spaces','recycler','recycler_info','recycler_prizes','trophies','plasto','marketplace','marketplace_own_items','spaces_new','soundmachine','guilds','guild_furni','info_duckets','info_rentables','info_pets','roomads','single_bundle','sold_ltd_items','badge_display','bots','pets','pets2','pets3','productpage1','room_bundle','recent_purchases','default_3x3_color_grouping','guild_forum','vip_buy','info_loyalty','loyalty_vip_buy','collectibles','petcustomization','frontpage_featured','builders_club_frontpage','builders_club_addons','builders_club_loyalty','root','monkey','niko','mad_money','recolorable_furniture','page_heading') NOT NULL DEFAULT 'default_3x3',
  `icon_color` int(11) NOT NULL DEFAULT 1,
  `icon_image` int(11) NOT NULL DEFAULT 1,
  `order_num` int(11) NOT NULL DEFAULT 1,
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `page_headline` varchar(1024) NOT NULL DEFAULT '',
  `page_teaser` varchar(64) NOT NULL DEFAULT '',
  `page_special` varchar(2048) DEFAULT '' COMMENT 'Gold Bubble: catalog_special_txtbg1 // Speech Bubble: catalog_special_txtbg2 // Place normal text in page_text_teaser',
  `page_text1` mediumtext DEFAULT NULL,
  `page_text2` mediumtext DEFAULT NULL,
  `page_text_details` mediumtext DEFAULT NULL,
  `page_text_teaser` mediumtext DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `catalog_target_offers` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `offer_code` varchar(32) NOT NULL,
  `title` varchar(128) NOT NULL DEFAULT '',
  `description` varchar(2048) NOT NULL DEFAULT '',
  `image` varchar(128) NOT NULL,
  `icon` varchar(128) NOT NULL,
  `end_timestamp` int(11) NOT NULL,
  `credits` int(11) NOT NULL DEFAULT 10,
  `points` int(11) NOT NULL DEFAULT 10,
  `points_type` int(11) NOT NULL DEFAULT 5,
  `purchase_limit` int(11) NOT NULL DEFAULT 5,
  `catalog_item` int(11) NOT NULL,
  `vars` varchar(1024) NOT NULL DEFAULT '' COMMENT 'List of strings seperated by a ;',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `chat_bubbles` (
  `type` int(11) NOT NULL AUTO_INCREMENT COMMENT 'Only 46 and higher will work',
  `name` varchar(255) NOT NULL DEFAULT '',
  `permission` varchar(255) NOT NULL DEFAULT '',
  `overridable` tinyint(1) NOT NULL DEFAULT 1,
  `triggers_talking_furniture` tinyint(1) NOT NULL DEFAULT 0,
  `catalog_item_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`type`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `chatlogs_private` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_from_id` int(11) NOT NULL,
  `user_to_id` int(11) NOT NULL,
  `message` varchar(255) NOT NULL,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_to_id` (`user_to_id`) USING BTREE,
  KEY `idx_chatlogs_private_pair` (`user_from_id`,`user_to_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `chatlogs_room` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `user_from_id` int(11) NOT NULL,
  `user_to_id` int(11) NOT NULL DEFAULT 0,
  `message` varchar(255) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `user_from_id` (`user_from_id`) USING BTREE,
  KEY `timestamp` (`timestamp`) USING BTREE,
  KEY `user_to_id` (`user_to_id`) USING BTREE,
  KEY `room_id` (`room_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `club_gift_claims` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `catalog_item_id` int(11) NOT NULL,
  `catalog_name` varchar(100) NOT NULL DEFAULT '',
  `claimed_at` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_club_gift_claims_user` (`user_id`,`claimed_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `commandlogs` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `command` varchar(256) NOT NULL DEFAULT '',
  `params` varchar(256) NOT NULL DEFAULT '',
  `succes` enum('no','yes') NOT NULL DEFAULT 'yes',
  PRIMARY KEY (`id`),
  KEY `user_data` (`user_id`,`timestamp`) USING BTREE,
  KEY `command` (`command`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `emulator_settings` (
  `key` varchar(100) NOT NULL,
  `value` varchar(512) NOT NULL,
  `comment` mediumtext DEFAULT '',
  PRIMARY KEY (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `emulator_texts` (
  `key` varchar(100) NOT NULL,
  `value` varchar(4096) NOT NULL,
  PRIMARY KEY (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `gift_wrappers` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `sprite_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `type` enum('gift','wrapper') NOT NULL DEFAULT 'wrapper',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `group_invitations` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `guild_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `inviter_id` int(11) NOT NULL DEFAULT 0,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `guild_user` (`guild_id`,`user_id`),
  KEY `user_id` (`user_id`,`id`),
  KEY `inviter_created` (`inviter_id`,`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `guide_tours` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `helper_id` int(11) NOT NULL DEFAULT 0,
  `noob_id` int(11) NOT NULL,
  `help_request` varchar(255) NOT NULL DEFAULT '',
  `recommended` enum('unknown','yes','no') NOT NULL DEFAULT 'unknown',
  `started_at` int(11) NOT NULL DEFAULT 0,
  `ended_at` int(11) NOT NULL DEFAULT 0,
  `messages` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `helper` (`helper_id`,`id`),
  KEY `noob` (`noob_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `guild_forum_views` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `guild_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `visited_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `user_guild` (`user_id`,`guild_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `guilds` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `name` varchar(50) NOT NULL DEFAULT '',
  `description` varchar(250) NOT NULL DEFAULT '',
  `room_id` int(11) NOT NULL DEFAULT 0,
  `state` int(11) NOT NULL DEFAULT 0,
  `rights` enum('0','1') NOT NULL DEFAULT '0',
  `color_one` int(11) NOT NULL DEFAULT 0,
  `color_two` int(11) NOT NULL DEFAULT 0,
  `badge` varchar(256) NOT NULL DEFAULT '',
  `date_created` int(11) NOT NULL,
  `forum` enum('0','1') NOT NULL DEFAULT '0',
  `read_forum` enum('EVERYONE','MEMBERS','ADMINS') NOT NULL DEFAULT 'EVERYONE',
  `post_messages` enum('EVERYONE','MEMBERS','ADMINS','OWNER') NOT NULL DEFAULT 'EVERYONE',
  `post_threads` enum('EVERYONE','MEMBERS','ADMINS','OWNER') NOT NULL DEFAULT 'EVERYONE',
  `mod_forum` enum('ADMINS','OWNER') NOT NULL DEFAULT 'ADMINS',
  `allow_private_invitations` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `data` (`room_id`,`user_id`) USING BTREE,
  KEY `name` (`name`) USING BTREE,
  KEY `description` (`description`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `guilds_elements` (
  `id` int(11) NOT NULL,
  `firstvalue` varchar(300) NOT NULL,
  `secondvalue` varchar(300) NOT NULL,
  `type` varchar(50) NOT NULL,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  UNIQUE KEY `id` (`id`,`type`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `guilds_forums_comments` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `thread_id` int(11) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `message` mediumtext NOT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `state` int(11) NOT NULL DEFAULT 0,
  `admin_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `thread_data` (`thread_id`,`user_id`,`created_at`,`state`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin ROW_FORMAT=DYNAMIC;

CREATE TABLE `guilds_forums_threads` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `guild_id` int(11) DEFAULT 0,
  `opener_id` int(11) DEFAULT 0,
  `subject` varchar(255) DEFAULT '',
  `posts_count` int(11) DEFAULT 0,
  `created_at` int(11) DEFAULT 0,
  `updated_at` int(11) DEFAULT 0,
  `state` int(11) DEFAULT 0,
  `pinned` tinyint(4) DEFAULT 0,
  `locked` tinyint(4) DEFAULT 0,
  `admin_id` int(11) DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_guild_forum_threads_guild_id` (`guild_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin ROW_FORMAT=DYNAMIC;

CREATE TABLE `guilds_members` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `guild_id` int(11) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `level_id` int(11) NOT NULL DEFAULT 0,
  `member_since` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `guild_id` (`guild_id`) USING BTREE,
  KEY `userdata` (`user_id`,`guild_id`) USING BTREE,
  KEY `level_id` (`level_id`) USING BTREE,
  KEY `member_since` (`member_since`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `housekeeping_log` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `timestamp` int(11) NOT NULL,
  `actor_id` int(11) NOT NULL,
  `actor_name` varchar(64) NOT NULL DEFAULT '',
  `target_type` varchar(16) NOT NULL DEFAULT 'user',
  `target_id` int(11) NOT NULL DEFAULT 0,
  `target_label` varchar(128) NOT NULL DEFAULT '',
  `action` varchar(64) NOT NULL DEFAULT '',
  `detail` varchar(500) NOT NULL DEFAULT '',
  `success` tinyint(4) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `timestamp` (`timestamp`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `housekeeping_user_notes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `author_id` int(11) NOT NULL,
  `author_name` varchar(64) NOT NULL DEFAULT '',
  `note` varchar(500) NOT NULL DEFAULT '',
  `created_at` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `item_plants` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_name` varchar(70) NOT NULL,
  `grow_counts` int(11) NOT NULL DEFAULT 1,
  `death_count` int(11) NOT NULL DEFAULT 2,
  PRIMARY KEY (`id`),
  UNIQUE KEY `item_name` (`item_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `item_plants_data` (
  `item_id` int(11) NOT NULL,
  `count_state` int(11) NOT NULL DEFAULT 0,
  `last_water_date` int(11) NOT NULL DEFAULT 0,
  `state` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `item_id` int(11) unsigned DEFAULT 0,
  `wall_pos` varchar(20) NOT NULL DEFAULT '',
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` double(10,6) NOT NULL DEFAULT 0.000000,
  `rot` int(11) NOT NULL DEFAULT 0,
  `extra_data` varchar(1024) NOT NULL DEFAULT '',
  `wired_data` varchar(10000) NOT NULL DEFAULT '',
  `limited_data` varchar(10) NOT NULL DEFAULT '0:0',
  `guild_id` int(11) NOT NULL DEFAULT 0,
  `expires` int(11) NOT NULL DEFAULT -1,
  `allow_underpass` tinyint(4) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `room_id` (`user_id`,`room_id`) USING BTREE,
  KEY `itemsdata` (`room_id`,`item_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `items_base` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `sprite_id` int(11) NOT NULL DEFAULT 0,
  `public_name` varchar(56) NOT NULL DEFAULT '',
  `item_name` varchar(70) NOT NULL,
  `type` varchar(3) NOT NULL DEFAULT 's',
  `width` int(11) NOT NULL DEFAULT 1,
  `length` int(11) NOT NULL DEFAULT 1,
  `stack_height` double(4,2) NOT NULL DEFAULT 0.00,
  `allow_stack` tinyint(1) NOT NULL DEFAULT 1,
  `allow_sit` tinyint(1) NOT NULL DEFAULT 0,
  `allow_lay` tinyint(1) NOT NULL DEFAULT 0,
  `allow_walk` tinyint(1) NOT NULL DEFAULT 0,
  `allow_gift` tinyint(1) NOT NULL DEFAULT 1,
  `allow_trade` tinyint(1) NOT NULL DEFAULT 1,
  `allow_recycle` tinyint(1) NOT NULL DEFAULT 0,
  `allow_marketplace_sell` tinyint(1) NOT NULL DEFAULT 0,
  `allow_inventory_stack` tinyint(1) NOT NULL DEFAULT 1,
  `interaction_type` varchar(500) NOT NULL DEFAULT 'default',
  `interaction_modes_count` int(11) NOT NULL DEFAULT 1,
  `vending_ids` varchar(255) NOT NULL DEFAULT '0',
  `multiheight` varchar(50) NOT NULL DEFAULT '0',
  `customparams` varchar(256) NOT NULL DEFAULT '',
  `effect_id_male` int(11) NOT NULL DEFAULT 0,
  `effect_id_female` int(11) NOT NULL DEFAULT 0,
  `clothing_on_walk` varchar(255) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_items_base_sprite_id` (`sprite_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `items_crackable` (
  `item_id` int(11) NOT NULL,
  `item_name` varchar(255) NOT NULL COMMENT 'Item name for identification',
  `count` int(11) NOT NULL,
  `prizes` varchar(255) NOT NULL DEFAULT '179:1' COMMENT 'Used in the format of item_id:chance;item_id_2:chance. item_id must be id in the items_base table. Default value for chance is 100.',
  `achievement_tick` varchar(64) NOT NULL,
  `achievement_cracked` varchar(64) NOT NULL,
  `required_effect` int(11) NOT NULL DEFAULT 0,
  `subscription_duration` int(11) DEFAULT NULL,
  `subscription_type` varchar(255) DEFAULT NULL COMMENT 'hc for Habbo Club, bc for Builders Club',
  PRIMARY KEY (`item_id`) USING BTREE,
  KEY `data` (`count`,`prizes`,`achievement_tick`,`achievement_cracked`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `items_highscore_data` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_id` int(11) NOT NULL,
  `user_ids` varchar(500) NOT NULL,
  `score` int(11) NOT NULL,
  `is_win` tinyint(1) DEFAULT 0,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `data` (`item_id`,`user_ids`) USING BTREE,
  KEY `status` (`is_win`,`score`,`timestamp`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `items_hoppers` (
  `item_id` int(11) NOT NULL,
  `base_item` int(11) NOT NULL,
  KEY `idx_items_hoppers_item_id` (`item_id`),
  KEY `idx_items_hoppers_base_item` (`base_item`,`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `items_teleports` (
  `teleport_one_id` int(11) NOT NULL,
  `teleport_two_id` int(11) NOT NULL,
  KEY `teleport_one_id` (`teleport_one_id`) USING BTREE,
  KEY `teleport_two_id` (`teleport_two_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `logs_economy` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `operation_id` varchar(96) NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `actor_id` int(10) unsigned DEFAULT NULL,
  `operation` varchar(64) NOT NULL,
  `reason` varchar(96) NOT NULL DEFAULT 'legacy.unspecified',
  `currency_type` int(11) NOT NULL,
  `amount` int(11) NOT NULL,
  `balance_before` int(11) NOT NULL,
  `balance_after` int(11) NOT NULL,
  `item_id` int(10) unsigned DEFAULT NULL,
  `context` varchar(255) NOT NULL DEFAULT '',
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_logs_economy_operation_id` (`operation_id`),
  KEY `idx_logs_economy_user_created` (`user_id`,`created_at`),
  KEY `idx_logs_economy_operation_created` (`operation`,`created_at`),
  KEY `idx_logs_economy_actor_created` (`actor_id`,`created_at`),
  KEY `idx_logs_economy_reason_created` (`reason`,`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `logs_hc_payday` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `timestamp` int(10) unsigned DEFAULT NULL,
  `user_id` int(10) unsigned DEFAULT NULL,
  `hc_streak` int(10) unsigned DEFAULT NULL,
  `total_coins_spent` int(10) unsigned DEFAULT NULL,
  `reward_coins_spent` int(10) unsigned DEFAULT NULL,
  `reward_streak` int(10) unsigned DEFAULT NULL,
  `total_payout` int(10) unsigned DEFAULT NULL,
  `currency` varchar(255) DEFAULT NULL,
  `claimed` tinyint(1) DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `timestamp` (`timestamp`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `logs_shop_purchases` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `timestamp` int(10) unsigned DEFAULT NULL,
  `user_id` int(11) DEFAULT NULL,
  `catalog_item_id` int(10) unsigned DEFAULT NULL,
  `item_ids` mediumtext DEFAULT NULL,
  `catalog_name` varchar(255) DEFAULT NULL,
  `cost_credits` int(11) DEFAULT NULL,
  `cost_points` int(11) DEFAULT NULL,
  `points_type` int(11) DEFAULT NULL,
  `amount` int(11) DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `timestamp` (`timestamp`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `messenger_categories` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(25) NOT NULL,
  `user_id` int(11) NOT NULL,
  UNIQUE KEY `identifier` (`id`) USING BTREE,
  KEY `idx_messenger_categories_user_id` (`user_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `messenger_conversations` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `type` enum('direct','group') NOT NULL,
  `direct_key` varchar(64) DEFAULT NULL,
  `name` varchar(100) DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  `updated_at` timestamp NOT NULL DEFAULT current_timestamp() ON UPDATE current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_messenger_direct_key` (`direct_key`),
  KEY `idx_messenger_updated` (`updated_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `messenger_friendrequests` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_to_id` int(11) NOT NULL DEFAULT 0,
  `user_from_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `uq_messenger_friendrequests_pair` (`user_to_id`,`user_from_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `messenger_friendships` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_one_id` int(11) NOT NULL DEFAULT 0,
  `user_two_id` int(11) NOT NULL DEFAULT 0,
  `relation` int(11) NOT NULL DEFAULT 0,
  `friends_since` int(11) NOT NULL DEFAULT 0,
  `category` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `uq_messenger_friendships_pair` (`user_one_id`,`user_two_id`),
  KEY `user_two_id` (`user_two_id`) USING BTREE,
  KEY `idx_messenger_friendships_user_category` (`user_one_id`,`category`,`user_two_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `messenger_members` (
  `conversation_id` bigint(20) unsigned NOT NULL,
  `user_id` int(11) NOT NULL,
  `role` enum('member','admin') NOT NULL DEFAULT 'member',
  `joined_message_id` bigint(20) unsigned DEFAULT NULL,
  `left_message_id` bigint(20) unsigned DEFAULT NULL,
  `last_read_message_id` bigint(20) unsigned DEFAULT NULL,
  `joined_at` timestamp NOT NULL DEFAULT current_timestamp(),
  `left_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`conversation_id`,`user_id`),
  KEY `idx_messenger_member_user` (`user_id`,`left_at`),
  CONSTRAINT `fk_messenger_member_conversation` FOREIGN KEY (`conversation_id`) REFERENCES `messenger_conversations` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `messenger_messages` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `conversation_id` bigint(20) unsigned NOT NULL,
  `sender_id` int(11) NOT NULL,
  `type` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `message` varchar(255) NOT NULL,
  `metadata` varchar(1024) DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  KEY `idx_messenger_page` (`conversation_id`,`id`),
  KEY `idx_messenger_retention` (`created_at`,`conversation_id`),
  CONSTRAINT `fk_messenger_message_conversation` FOREIGN KEY (`conversation_id`) REFERENCES `messenger_conversations` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `messenger_offline` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `user_from_id` int(11) NOT NULL DEFAULT 0,
  `message` varchar(500) NOT NULL,
  `sended_on` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_messenger_offline_user_id` (`user_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `mystery_box_prizes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `catalog_item_id` int(11) NOT NULL,
  `colour` varchar(32) NOT NULL DEFAULT '',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `weight` int(11) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `colour_enabled` (`colour`,`enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `namechange_log` (
  `user_id` int(11) NOT NULL,
  `old_name` varchar(32) NOT NULL,
  `new_name` varchar(32) NOT NULL,
  `timestamp` int(11) NOT NULL,
  KEY `idx_namechange_log_user_time` (`user_id`,`timestamp`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `navigator_flatcats` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `min_rank` int(11) NOT NULL DEFAULT 0,
  `caption_save` varchar(32) NOT NULL DEFAULT 'caption_save',
  `caption` varchar(100) NOT NULL,
  `can_trade` enum('0','1') NOT NULL DEFAULT '1',
  `max_user_count` int(11) NOT NULL DEFAULT 100,
  `public` enum('0','1') NOT NULL DEFAULT '0',
  `list_type` int(11) NOT NULL DEFAULT 0 COMMENT 'Display mode in the navigator. 0 for list, 1 for thumbnails.',
  `order_num` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `navigator_lifted_rooms` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `area_id` int(11) NOT NULL DEFAULT 0,
  `image` varchar(255) NOT NULL DEFAULT '',
  `caption` varchar(100) NOT NULL DEFAULT '',
  `order_num` int(11) NOT NULL DEFAULT 0,
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  PRIMARY KEY (`id`),
  KEY `idx_navigator_lifted_rooms_order` (`visible`,`order_num`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `navigator_publiccats` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(32) NOT NULL DEFAULT 'Staff Picks',
  `image` enum('0','1') NOT NULL DEFAULT '0',
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  `order_num` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `navigator_publics` (
  `public_cat_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  `visible` enum('0','1') NOT NULL DEFAULT '1'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `password_resets` (
  `user_id` int(11) NOT NULL,
  `token` varchar(128) NOT NULL,
  `expires_at` timestamp NOT NULL,
  `created_ip` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`user_id`),
  UNIQUE KEY `idx_token` (`token`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `permission_audit` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `timestamp` int(11) NOT NULL,
  `actor_id` int(11) NOT NULL DEFAULT 0,
  `actor_name` varchar(64) NOT NULL DEFAULT '',
  `action` varchar(32) NOT NULL,
  `target_type` varchar(16) NOT NULL,
  `target_id` int(11) NOT NULL,
  `subject` varchar(64) NOT NULL DEFAULT '',
  `old_value` varchar(64) NOT NULL DEFAULT '',
  `new_value` varchar(64) NOT NULL DEFAULT '',
  `via` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`),
  KEY `target` (`target_type`,`target_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `permission_definitions` (
  `permission_key` varchar(64) NOT NULL,
  `max_value` tinyint(3) unsigned NOT NULL DEFAULT 1,
  `comment` mediumtext NOT NULL,
  `rank_1` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `rank_2` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `rank_3` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `rank_4` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `rank_5` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `rank_6` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `rank_7` tinyint(3) unsigned NOT NULL DEFAULT 0,
  PRIMARY KEY (`permission_key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `permission_ranks` (
  `id` int(11) NOT NULL,
  `rank_name` varchar(25) NOT NULL,
  `hidden_rank` tinyint(1) NOT NULL DEFAULT 0,
  `badge` varchar(12) NOT NULL DEFAULT '',
  `job_description` varchar(255) NOT NULL DEFAULT 'Here to help',
  `staff_color` varchar(8) NOT NULL DEFAULT '#327fa8',
  `staff_background` varchar(255) NOT NULL DEFAULT 'staff-bg.png',
  `level` int(11) NOT NULL DEFAULT 1,
  `room_effect` int(11) NOT NULL DEFAULT 0,
  `log_commands` enum('0','1') NOT NULL DEFAULT '0',
  `prefix` varchar(5) NOT NULL DEFAULT '',
  `prefix_color` varchar(7) NOT NULL DEFAULT '',
  `auto_credits_amount` int(11) DEFAULT 0,
  `auto_pixels_amount` int(11) DEFAULT 0,
  `auto_gotw_amount` int(11) DEFAULT 0,
  `auto_points_amount` int(11) DEFAULT 0,
  `soundboard_cooldown_seconds` int(11) NOT NULL DEFAULT 60,
  `max_rooms` int(11) NOT NULL DEFAULT 0,
  `max_friends` int(11) NOT NULL DEFAULT 0,
  `max_favourite_rooms` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_actions` (
  `ID` int(11) NOT NULL AUTO_INCREMENT,
  `pet_type` int(11) NOT NULL,
  `pet_name` varchar(32) NOT NULL,
  `offspring_type` int(11) NOT NULL DEFAULT -1,
  `happy_actions` varchar(100) NOT NULL DEFAULT '',
  `tired_actions` varchar(100) NOT NULL DEFAULT '',
  `random_actions` varchar(100) NOT NULL DEFAULT '',
  `can_swim` enum('1','0') DEFAULT '0',
  PRIMARY KEY (`ID`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_breeding_races` (
  `pet_type` int(11) NOT NULL,
  `rarity_level` int(11) NOT NULL,
  `breed` int(11) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_breeds` (
  `race` int(11) NOT NULL,
  `color_one` int(11) NOT NULL,
  `color_two` int(11) NOT NULL,
  `has_color_one` enum('0','1') NOT NULL DEFAULT '0',
  `has_color_two` enum('0','1') NOT NULL DEFAULT '0',
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  UNIQUE KEY `idx_name` (`race`,`color_one`,`color_two`,`has_color_one`,`has_color_two`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_commands` (
  `pet_id` int(11) NOT NULL,
  `command_id` int(11) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_commands_data` (
  `command_id` int(11) NOT NULL,
  `text` varchar(15) NOT NULL,
  `required_level` int(11) NOT NULL,
  `reward_xp` int(11) NOT NULL DEFAULT 5,
  `cost_happiness` int(11) NOT NULL DEFAULT 0,
  `cost_energy` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`command_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_items` (
  `pet_id` int(11) NOT NULL COMMENT 'Leave 0 to have it affect all pet types.',
  `item_id` int(11) NOT NULL COMMENT 'Item id of a item having one of the following interactions: nest, pet_food, pet_drink'
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `pet_vocals` (
  `pet_id` int(11) NOT NULL DEFAULT 0 COMMENT 'Leave 0 to have it apply to all pet types.',
  `type` enum('DISOBEY','DRINKING','EATING','GENERIC_HAPPY','GENERIC_NEUTRAL','GENERIC_SAD','GREET_OWNER','HUNGRY','LEVEL_UP','MUTED','PLAYFUL','SLEEPING','THIRSTY','TIRED','UNKNOWN_COMMAND') NOT NULL DEFAULT 'GENERIC_HAPPY',
  `message` varchar(100) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_bans` (
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `ends` int(11) NOT NULL,
  KEY `idx_room_bans_room_user_ends` (`room_id`,`user_id`,`ends`),
  KEY `idx_room_bans_ends` (`ends`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_competition_entries` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `competition_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  `submitted_at` int(11) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL,
  `votes` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `competition_room` (`competition_id`,`room_id`),
  UNIQUE KEY `competition_user` (`competition_id`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `room_competitions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(64) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `name` varchar(128) NOT NULL DEFAULT '',
  `required_furni` varchar(512) NOT NULL DEFAULT '',
  `submit_ends` int(11) NOT NULL DEFAULT 0,
  `submit_starts` int(11) NOT NULL DEFAULT 0,
  `vote_ends` int(11) NOT NULL DEFAULT 0,
  `vote_starts` int(11) NOT NULL DEFAULT 0,
  `votes_per_user` int(11) NOT NULL DEFAULT 3,
  `rooms_created_after` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `code` (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `room_competition_votes` (
  `competition_id` int(11) NOT NULL,
  `entry_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `voted_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`competition_id`,`entry_id`,`user_id`),
  KEY `competition_user` (`competition_id`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `room_enter_log` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `exit_timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `room_enter_log_room_id` (`room_id`) USING BTREE,
  KEY `room_enter_log_user_entry` (`user_id`,`timestamp`) USING BTREE,
  KEY `exit_timestamp` (`exit_timestamp`) USING BTREE,
  KEY `timestamps` (`timestamp`,`exit_timestamp`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_furni_wired_variables` (
  `room_id` int(11) NOT NULL,
  `furni_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `value` int(11) DEFAULT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`,`furni_id`,`variable_item_id`),
  KEY `idx_room_furni_wired_variables_room_item` (`room_id`,`variable_item_id`),
  KEY `idx_room_furni_wired_variables_furni` (`furni_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_game_scores` (
  `room_id` int(11) NOT NULL,
  `game_start_timestamp` int(11) NOT NULL,
  `game_name` varchar(64) NOT NULL DEFAULT '',
  `user_id` int(11) NOT NULL,
  `team_id` int(11) NOT NULL,
  `score` int(11) NOT NULL,
  `team_score` int(11) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_models` (
  `name` varchar(100) NOT NULL,
  `door_x` int(11) NOT NULL,
  `door_y` int(11) NOT NULL,
  `door_dir` int(11) NOT NULL DEFAULT 2,
  `heightmap` mediumtext NOT NULL,
  `public_items` mediumtext NOT NULL,
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  PRIMARY KEY (`name`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_models_custom` (
  `id` int(11) NOT NULL,
  `name` varchar(100) NOT NULL,
  `door_x` int(11) NOT NULL,
  `door_y` int(11) NOT NULL,
  `door_dir` int(11) NOT NULL,
  `heightmap` mediumtext NOT NULL,
  UNIQUE KEY `id` (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_mutes` (
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `ends` int(11) NOT NULL,
  KEY `idx_room_mutes_ends` (`ends`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_promotions` (
  `room_id` int(11) NOT NULL,
  `title` varchar(127) NOT NULL,
  `description` varchar(1024) NOT NULL,
  `end_timestamp` int(11) NOT NULL DEFAULT 0,
  `start_timestamp` int(11) NOT NULL DEFAULT -1,
  `category` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `room_id` (`room_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_rights` (
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  KEY `idx_room_rights_room_user` (`room_id`,`user_id`),
  KEY `idx_room_rights_user_room` (`user_id`,`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_templates` (
  `template_id` int(11) NOT NULL AUTO_INCREMENT,
  `title` varchar(128) NOT NULL DEFAULT '',
  `description` varchar(256) NOT NULL DEFAULT '',
  `thumbnail` varchar(512) NOT NULL DEFAULT '',
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `name` varchar(50) NOT NULL DEFAULT '',
  `room_description` varchar(250) NOT NULL DEFAULT '',
  `model` varchar(100) NOT NULL,
  `password` varchar(50) NOT NULL DEFAULT '',
  `state` enum('open','locked','password','invisible') NOT NULL DEFAULT 'open',
  `users_max` int(11) NOT NULL DEFAULT 25,
  `category` int(11) NOT NULL DEFAULT 0,
  `paper_floor` varchar(50) NOT NULL DEFAULT '0.0',
  `paper_wall` varchar(50) NOT NULL DEFAULT '0.0',
  `paper_landscape` varchar(50) NOT NULL DEFAULT '0.0',
  `thickness_wall` int(11) NOT NULL DEFAULT 0,
  `thickness_floor` int(11) NOT NULL DEFAULT 0,
  `moodlight_data` varchar(2048) NOT NULL DEFAULT '',
  `override_model` enum('0','1') NOT NULL DEFAULT '0',
  `trade_mode` int(2) NOT NULL DEFAULT 2,
  `heightmap` mediumtext NOT NULL DEFAULT '',
  `door_x` int(11) NOT NULL DEFAULT 0,
  `door_y` int(11) NOT NULL DEFAULT 0,
  `door_dir` int(4) NOT NULL DEFAULT 2,
  PRIMARY KEY (`template_id`),
  KEY `enabled_sort` (`enabled`,`sort_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_templates_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `template_id` int(11) NOT NULL,
  `item_id` int(11) unsigned NOT NULL,
  `wall_pos` varchar(20) NOT NULL DEFAULT '',
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` double(10,6) NOT NULL DEFAULT 0.000000,
  `rot` int(11) NOT NULL DEFAULT 0,
  `extra_data` varchar(2096) NOT NULL DEFAULT '',
  `wired_data` varchar(4096) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `template_id` (`template_id`),
  KEY `fk_rt_items_item_base` (`item_id`),
  CONSTRAINT `fk_rt_items_item_base` FOREIGN KEY (`item_id`) REFERENCES `items_base` (`id`) ON DELETE CASCADE,
  CONSTRAINT `fk_rt_items_template` FOREIGN KEY (`template_id`) REFERENCES `room_templates` (`template_id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_trade_log` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_one_id` int(11) NOT NULL,
  `user_two_id` int(11) NOT NULL,
  `user_one_ip` varchar(45) NOT NULL,
  `user_two_ip` varchar(45) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `user_one_item_count` int(11) NOT NULL,
  `user_two_item_count` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_one_id` (`user_one_id`) USING BTREE,
  KEY `user_two_id` (`user_two_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_trade_log_items` (
  `id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  UNIQUE KEY `id` (`id`,`item_id`,`user_id`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_trax` (
  `room_id` int(11) NOT NULL,
  `trax_item_id` int(11) NOT NULL,
  `playing_item_id` int(11) NOT NULL DEFAULT 0,
  `playing_position_ms` int(11) NOT NULL DEFAULT 0,
  KEY `idx_room_trax_room_item` (`room_id`,`trax_item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_user_wired_variables` (
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `value` int(11) DEFAULT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`,`user_id`,`variable_item_id`),
  KEY `idx_room_user_wired_variables_user` (`user_id`),
  KEY `idx_room_user_wired_variables_room_item_value` (`room_id`,`variable_item_id`,`value`,`user_id`),
  KEY `idx_room_user_wired_variables_room_item_created` (`room_id`,`variable_item_id`,`created_at`,`user_id`),
  KEY `idx_room_user_wired_variables_room_item_updated` (`room_id`,`variable_item_id`,`updated_at`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_votes` (
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  KEY `idx_room_votes_user_room` (`user_id`,`room_id`),
  KEY `idx_room_votes_room_id` (`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_wired_settings` (
  `room_id` int(11) NOT NULL,
  `inspect_mask` int(11) NOT NULL DEFAULT 0 COMMENT 'Bitmask for who can open and inspect Wired in the room. 1=everyone, 2=users with rights, 4=group members, 8=group admins.',
  `modify_mask` int(11) NOT NULL DEFAULT 0 COMMENT 'Bitmask for who can modify Wired in the room. 2=users with rights, 4=group members, 8=group admins.',
  `timezone` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`room_id`),
  CONSTRAINT `fk_room_wired_settings_room_id` FOREIGN KEY (`room_id`) REFERENCES `rooms` (`id`) ON DELETE CASCADE ON UPDATE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_wordfilter` (
  `room_id` int(11) NOT NULL,
  `word` varchar(25) NOT NULL,
  UNIQUE KEY `unique_index` (`room_id`,`word`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `rooms` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `owner_id` int(11) NOT NULL DEFAULT 0,
  `owner_name` varchar(25) NOT NULL DEFAULT '',
  `name` varchar(60) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL DEFAULT '',
  `description` varchar(512) NOT NULL DEFAULT '',
  `model` varchar(20) NOT NULL DEFAULT 'model_a',
  `password` varchar(30) NOT NULL DEFAULT '',
  `state` enum('open','locked','password','invisible','friends_only') NOT NULL DEFAULT 'open',
  `users` int(11) NOT NULL DEFAULT 0,
  `users_max` int(11) NOT NULL DEFAULT 25,
  `guild_id` int(11) NOT NULL DEFAULT 0,
  `category` int(11) NOT NULL DEFAULT 1,
  `score` int(11) NOT NULL DEFAULT 0,
  `paper_floor` varchar(5) NOT NULL DEFAULT '0.0',
  `paper_wall` varchar(5) NOT NULL DEFAULT '0.0',
  `paper_landscape` varchar(5) NOT NULL DEFAULT '0.0',
  `thickness_wall` int(11) NOT NULL DEFAULT 0,
  `wall_height` int(11) NOT NULL DEFAULT -1,
  `thickness_floor` int(11) NOT NULL DEFAULT 0,
  `moodlight_data` varchar(254) NOT NULL DEFAULT '2,1,1,#000000,255;2,3,1,#000000,255;2,3,1,#000000,255;',
  `tags` varchar(500) NOT NULL DEFAULT '',
  `is_public` enum('0','1') NOT NULL DEFAULT '0',
  `is_staff_picked` enum('0','1') NOT NULL DEFAULT '0',
  `allow_other_pets` enum('0','1') NOT NULL DEFAULT '0',
  `allow_other_pets_eat` enum('0','1') NOT NULL DEFAULT '0',
  `mute_all_pets` tinyint(1) NOT NULL DEFAULT 0,
  `allow_walkthrough` enum('0','1') NOT NULL DEFAULT '1',
  `leave_on_door_tile` tinyint(1) NOT NULL DEFAULT 1,
  `allow_hidewall` enum('0','1') NOT NULL DEFAULT '0',
  `chat_mode` int(11) NOT NULL DEFAULT 0,
  `chat_weight` int(11) NOT NULL DEFAULT 1,
  `chat_speed` int(11) NOT NULL DEFAULT 1,
  `chat_hearing_distance` int(11) NOT NULL DEFAULT 50,
  `chat_protection` int(11) NOT NULL DEFAULT 2,
  `override_model` enum('0','1') NOT NULL DEFAULT '0',
  `who_can_mute` int(11) NOT NULL DEFAULT 0,
  `who_can_kick` int(11) NOT NULL DEFAULT 0,
  `who_can_ban` int(11) NOT NULL DEFAULT 0,
  `poll_id` int(11) NOT NULL DEFAULT 0,
  `roller_speed` int(11) NOT NULL DEFAULT 4,
  `promoted` enum('0','1') NOT NULL DEFAULT '0',
  `trade_mode` int(11) NOT NULL DEFAULT 2,
  `move_diagonally` enum('0','1') NOT NULL DEFAULT '1',
  `jukebox_active` enum('0','1') NOT NULL DEFAULT '0',
  `hidewired` enum('0','1') NOT NULL DEFAULT '0',
  `is_forsale` enum('0','1','2') NOT NULL DEFAULT '0',
  `allow_underpass` enum('0','1') NOT NULL DEFAULT '0',
  `idle_sleep_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `idle_sleep_timeout_seconds` int(11) NOT NULL DEFAULT 0,
  `idle_autokick_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `idle_autokick_timeout_seconds` int(11) NOT NULL DEFAULT 0,
  `builders_club_trial_locked` tinyint(1) NOT NULL DEFAULT 0,
  `builders_club_original_state` varchar(16) NOT NULL DEFAULT 'open',
  `youtube_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `soundboard_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `date_created` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `owner_name` (`owner_name`) USING BTREE,
  KEY `owner_id` (`owner_id`) USING BTREE,
  KEY `guild_id` (`guild_id`) USING BTREE,
  KEY `category` (`category`) USING BTREE,
  KEY `public_status` (`is_public`,`is_staff_picked`) USING BTREE,
  KEY `togehter_data` (`name`,`owner_name`,`guild_id`) USING BTREE,
  KEY `tags` (`tags`) USING BTREE,
  KEY `state` (`state`) USING BTREE,
  KEY `description` (`description`) USING BTREE,
  KEY `users` (`users`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `sanction_levels` (
  `level` int(11) NOT NULL,
  `type` enum('ALERT','BAN','MUTE') NOT NULL,
  `hour_length` int(11) NOT NULL,
  `probation_days` int(11) NOT NULL,
  PRIMARY KEY (`level`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `sanctions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `habbo_id` int(11) NOT NULL DEFAULT 0,
  `sanction_level` int(11) NOT NULL DEFAULT 0,
  `probation_timestamp` int(11) NOT NULL DEFAULT 0,
  `reason` varchar(255) NOT NULL DEFAULT '',
  `trade_locked_until` int(11) NOT NULL DEFAULT 0,
  `is_muted` tinyint(1) NOT NULL DEFAULT 0,
  `mute_duration` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_sanctions_habbo_id` (`habbo_id`,`id`),
  KEY `idx_sanctions_habbo_trade_lock` (`habbo_id`,`trade_locked_until`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `session_recovery_tickets` (
  `user_id` int(11) NOT NULL,
  `token_hash` binary(32) NOT NULL,
  `issued_at` timestamp(3) NOT NULL,
  `recoverable_until` timestamp(3) NULL DEFAULT NULL,
  `consumed_at` timestamp(3) NULL DEFAULT NULL,
  PRIMARY KEY (`user_id`),
  UNIQUE KEY `uq_session_recovery_token_hash` (`token_hash`),
  KEY `idx_session_recovery_expiry` (`recoverable_until`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `soundtracks` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(32) NOT NULL,
  `name` varchar(100) NOT NULL,
  `author` varchar(50) NOT NULL,
  `track` mediumtext NOT NULL,
  `length` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `special_enables` (
  `effect_id` int(11) NOT NULL,
  `min_rank` int(11) NOT NULL,
  UNIQUE KEY `effect_id` (`effect_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `support_cfh_categories` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name_internal` varchar(255) DEFAULT NULL,
  `name_external` varchar(255) DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `support_cfh_topics` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `category_id` int(11) DEFAULT NULL,
  `name_internal` varchar(255) DEFAULT NULL,
  `name_external` varchar(255) DEFAULT NULL,
  `action` enum('mods','auto_ignore','auto_reply') DEFAULT 'mods',
  `ignore_target` enum('0','1') NOT NULL DEFAULT '0',
  `auto_reply` mediumtext DEFAULT NULL,
  `default_sanction` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `support_issue_categories` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL DEFAULT 'PII',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `support_issue_presets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `category` int(11) NOT NULL DEFAULT 1,
  `name` varchar(100) NOT NULL DEFAULT '',
  `message` varchar(300) NOT NULL DEFAULT '',
  `reminder` varchar(100) NOT NULL,
  `ban_for` int(11) NOT NULL DEFAULT 0 COMMENT '100000 = perm ban',
  `mute_for` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `support_presets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `type` enum('user','room') NOT NULL DEFAULT 'user',
  `preset` varchar(200) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `support_tickets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `state` int(11) NOT NULL DEFAULT 0,
  `type` int(11) NOT NULL DEFAULT 1,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  `score` int(11) NOT NULL DEFAULT 0,
  `sender_id` int(11) NOT NULL DEFAULT 0,
  `reported_id` int(11) NOT NULL DEFAULT 0,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `mod_id` int(11) NOT NULL DEFAULT 0,
  `issue` varchar(2000) NOT NULL DEFAULT '',
  `category` int(11) NOT NULL DEFAULT 0,
  `group_id` int(11) NOT NULL,
  `thread_id` int(11) NOT NULL,
  `comment_id` int(11) NOT NULL,
  `photo_item_id` int(11) NOT NULL DEFAULT -1,
  `closed_timestamp` int(11) NOT NULL DEFAULT 0,
  `sanctioned` tinyint(1) NOT NULL DEFAULT 0,
  `sanction_auto` tinyint(1) NOT NULL DEFAULT 0,
  `appeal_state` tinyint(4) NOT NULL DEFAULT 0,
  `appeal_timestamp` int(11) NOT NULL DEFAULT 0,
  `appeal_resolved_timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `state` (`state`) USING BTREE,
  KEY `type` (`type`) USING BTREE,
  KEY `timestamp` (`timestamp`) USING BTREE,
  KEY `user_data` (`sender_id`,`reported_id`) USING BTREE,
  KEY `room_id` (`room_id`) USING BTREE,
  KEY `issue` (`issue`(191)) USING BTREE,
  KEY `sender_timestamp` (`sender_id`,`timestamp`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `trax_playlist` (
  `trax_item_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `ui_news` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `title` varchar(150) NOT NULL,
  `body` text NOT NULL,
  `image` mediumtext DEFAULT NULL,
  `link_text` varchar(80) NOT NULL DEFAULT '',
  `link_url` varchar(255) NOT NULL DEFAULT '',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  KEY `idx_ui_news_enabled_sort` (`enabled`,`sort_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `user_cautions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `staff_id` int(11) NOT NULL DEFAULT 0,
  `type` varchar(16) NOT NULL DEFAULT 'ALERT',
  `reason` varchar(255) NOT NULL DEFAULT '',
  `length_hours` int(11) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_user_cautions_user` (`user_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `user_nick_icons` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `icon_key` varchar(50) NOT NULL,
  `active` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_user_icon` (`user_id`,`icon_key`),
  KEY `idx_user_active` (`user_id`,`active`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `user_permission_overrides` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `permission_key` varchar(64) NOT NULL,
  `value` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `expires_at` int(11) NOT NULL DEFAULT 0,
  `reason` varchar(255) NOT NULL DEFAULT '',
  `created_by` int(11) NOT NULL DEFAULT 0,
  `created_by_name` varchar(64) NOT NULL DEFAULT '',
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `user_key` (`user_id`,`permission_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `user_prefixes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `text` varchar(50) NOT NULL,
  `color` varchar(255) NOT NULL DEFAULT '#FFFFFF',
  `icon` varchar(50) NOT NULL DEFAULT '',
  `effect` varchar(50) NOT NULL DEFAULT '',
  `font` varchar(50) NOT NULL DEFAULT '',
  `catalog_prefix_id` int(11) NOT NULL DEFAULT 0,
  `display_name` varchar(100) NOT NULL DEFAULT '',
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `is_custom` tinyint(1) NOT NULL DEFAULT 1,
  `active` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_user_active` (`user_id`,`active`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `user_temporary_ranks` (
  `user_id` int(11) NOT NULL,
  `rank_id` int(11) NOT NULL,
  `previous_rank_id` int(11) NOT NULL,
  `expires_at` int(11) NOT NULL,
  `set_by` int(11) NOT NULL DEFAULT 0,
  `set_by_name` varchar(64) NOT NULL DEFAULT '',
  `reason` varchar(255) NOT NULL DEFAULT '',
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`),
  KEY `expires_at` (`expires_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `user_visual_settings` (
  `user_id` int(11) NOT NULL,
  `display_order` varchar(50) NOT NULL DEFAULT 'icon-prefix-name',
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `user_window_settings` (
  `user_id` int(11) NOT NULL,
  `x` int(11) NOT NULL DEFAULT 100,
  `y` int(11) NOT NULL DEFAULT 100,
  `width` int(11) NOT NULL DEFAULT 435,
  `height` int(11) NOT NULL DEFAULT 535,
  `open_searches` enum('0','1') NOT NULL DEFAULT '0',
  KEY `idx_user_window_settings_user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `username` varchar(25) NOT NULL,
  `real_name` varchar(25) NOT NULL DEFAULT 'KREWS DEV',
  `password` varchar(64) NOT NULL,
  `mail` varchar(500) DEFAULT NULL,
  `mail_verified` enum('0','1') NOT NULL DEFAULT '0',
  `account_created` int(11) NOT NULL,
  `account_day_of_birth` int(11) NOT NULL DEFAULT 0,
  `last_login` int(11) unsigned NOT NULL DEFAULT 0,
  `last_online` int(11) NOT NULL DEFAULT 0,
  `motto` varchar(127) NOT NULL DEFAULT '',
  `look` varchar(256) NOT NULL DEFAULT 'hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.fa-1201.ca-1804-64',
  `gender` enum('M','F') NOT NULL DEFAULT 'M',
  `rank` int(11) NOT NULL DEFAULT 1,
  `credits` int(11) NOT NULL DEFAULT 2500,
  `pixels` int(11) NOT NULL DEFAULT 500,
  `points` int(11) NOT NULL DEFAULT 10,
  `online` enum('0','1','2') NOT NULL DEFAULT '0',
  `auth_ticket` varchar(256) NOT NULL DEFAULT '',
  `ip_register` varchar(45) NOT NULL,
  `ip_current` varchar(45) NOT NULL COMMENT 'Have your CMS update this IP. If you do not do this IP banning won''t work!',
  `machine_id` varchar(64) NOT NULL DEFAULT '',
  `home_room` int(11) NOT NULL DEFAULT 0,
  `secret_key` varchar(40) DEFAULT NULL,
  `pincode` varchar(11) DEFAULT NULL,
  `extra_rank` int(11) DEFAULT NULL,
  `auth_ticket_expires_at` timestamp NULL DEFAULT NULL,
  `remember_token_hash` varchar(64) NOT NULL DEFAULT '',
  `remember_token_expires_at` int(11) unsigned NOT NULL DEFAULT 0,
  `access_token_version` bigint(20) NOT NULL DEFAULT 0,
  `background_id` int(11) NOT NULL DEFAULT 0,
  `background_border_id` int(11) NOT NULL DEFAULT 0,
  `profile_banner_id` int(11) NOT NULL DEFAULT 0,
  `profile_accent_id` int(11) NOT NULL DEFAULT 0,
  `profile_avatar_direction` tinyint(3) NOT NULL DEFAULT 2,
  `profile_avatar_offset_x` tinyint(3) NOT NULL DEFAULT 0,
  `profile_avatar_offset_y` tinyint(3) NOT NULL DEFAULT 0,
  `profile_banner_image` varchar(64) DEFAULT NULL,
  `profile_background_image` varchar(64) DEFAULT NULL,
  `profile_background_style` varchar(32) NOT NULL DEFAULT '',
  `profile_images_blocked` int(11) NOT NULL DEFAULT 0,
  `background_stand_id` int(11) NOT NULL DEFAULT 0,
  `background_overlay_id` int(11) NOT NULL DEFAULT 0,
  `background_card_id` int(11) NOT NULL DEFAULT 0,
  `last_username_change` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `username` (`username`) USING BTREE,
  KEY `account_created` (`account_created`) USING BTREE,
  KEY `last_login` (`last_login`) USING BTREE,
  KEY `last_online` (`last_online`) USING BTREE,
  KEY `auth_ticket` (`auth_ticket`) USING BTREE,
  KEY `idx_users_ip_register` (`ip_register`),
  KEY `idx_users_mail` (`mail`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_achievements` (
  `user_id` int(11) NOT NULL,
  `achievement_name` varchar(255) NOT NULL,
  `progress` int(11) NOT NULL DEFAULT 1,
  UNIQUE KEY `uq_users_achievements_user_achievement` (`user_id`,`achievement_name`),
  KEY `achievement_name` (`achievement_name`) USING BTREE,
  KEY `progress` (`progress`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_achievements_queue` (
  `user_id` int(11) NOT NULL,
  `achievement_id` int(11) NOT NULL,
  `amount` int(11) NOT NULL,
  UNIQUE KEY `unique_index` (`user_id`,`achievement_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_badges` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `slot_id` int(11) NOT NULL DEFAULT 0,
  `badge_code` varchar(32) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `uq_users_badges_user_badge` (`user_id`,`badge_code`),
  KEY `idx_users_badges_user_badge_slot` (`user_id`,`badge_code`,`slot_id`),
  KEY `idx_users_badges_badge_user` (`badge_code`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_blocked` (
  `user_id` int(11) NOT NULL,
  `target_id` int(11) NOT NULL,
  PRIMARY KEY (`user_id`,`target_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_catalog_new_additions` (
  `user_id` int(11) NOT NULL,
  `last_seen_offer_id` int(11) NOT NULL DEFAULT 0,
  `seen_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_chat_styles` (
  `user_id` int(11) NOT NULL,
  `style_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`style_id`),
  KEY `style_id` (`style_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_clothing` (
  `user_id` int(11) NOT NULL,
  `clothing_id` int(11) NOT NULL,
  UNIQUE KEY `user_id` (`user_id`,`clothing_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_currency` (
  `user_id` int(11) NOT NULL,
  `type` int(11) NOT NULL,
  `amount` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`type`) USING BTREE,
  KEY `amount` (`amount`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_effects` (
  `user_id` int(11) NOT NULL,
  `effect` int(11) NOT NULL,
  `duration` int(11) NOT NULL DEFAULT 86400,
  `activation_timestamp` int(11) NOT NULL DEFAULT -1,
  `total` int(11) NOT NULL DEFAULT 1,
  UNIQUE KEY `user_id` (`user_id`,`effect`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_favorite_rooms` (
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  UNIQUE KEY `user_id` (`user_id`,`room_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_first_login_setup` (
  `user_id` int(11) NOT NULL,
  `completed` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `users_ignored` (
  `user_id` int(11) NOT NULL,
  `target_id` int(11) NOT NULL,
  KEY `user_id` (`user_id`,`target_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_navigator_settings` (
  `user_id` int(11) NOT NULL,
  `caption` varchar(128) NOT NULL,
  `list_type` enum('list','thumbnails') NOT NULL DEFAULT 'list',
  `display` enum('visible','collapsed') NOT NULL DEFAULT 'visible',
  UNIQUE KEY `uq_users_navigator_settings_caption` (`user_id`,`caption`),
  KEY `list_type` (`list_type`) USING BTREE,
  KEY `display` (`display`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_pets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  `name` varchar(15) NOT NULL DEFAULT 'User Pet',
  `race` int(11) NOT NULL,
  `type` int(11) NOT NULL,
  `color` varchar(6) NOT NULL,
  `happiness` int(11) NOT NULL DEFAULT 100,
  `experience` int(11) NOT NULL DEFAULT 0,
  `energy` int(11) NOT NULL DEFAULT 100,
  `hunger` int(11) NOT NULL DEFAULT 0,
  `thirst` int(11) NOT NULL DEFAULT 0,
  `respect` int(11) NOT NULL DEFAULT 0,
  `created` int(11) NOT NULL,
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` double NOT NULL DEFAULT 0,
  `rot` int(11) NOT NULL DEFAULT 0,
  `hair_style` int(11) NOT NULL DEFAULT -1,
  `hair_color` int(11) NOT NULL DEFAULT 0,
  `saddle` enum('0','1') NOT NULL DEFAULT '0',
  `ride` enum('0','1') NOT NULL DEFAULT '0',
  `mp_type` int(11) NOT NULL DEFAULT 0,
  `mp_color` int(11) NOT NULL DEFAULT 0,
  `mp_nose` int(11) NOT NULL DEFAULT 0,
  `mp_nose_color` tinyint(4) NOT NULL DEFAULT 0,
  `mp_eyes` int(11) NOT NULL DEFAULT 0,
  `mp_eyes_color` tinyint(4) NOT NULL DEFAULT 0,
  `mp_mouth` int(11) NOT NULL DEFAULT 0,
  `mp_mouth_color` tinyint(4) NOT NULL DEFAULT 0,
  `mp_death_timestamp` int(11) NOT NULL DEFAULT 0,
  `mp_breedable` enum('0','1') NOT NULL DEFAULT '0',
  `mp_allow_breed` enum('0','1') NOT NULL DEFAULT '0',
  `gnome_data` varchar(80) NOT NULL DEFAULT '',
  `mp_is_dead` tinyint(1) NOT NULL DEFAULT 0,
  `saddle_item_id` int(11) DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_users_pets_user_room` (`user_id`,`room_id`),
  KEY `idx_users_pets_room_id` (`room_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_profile_images` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `kind` enum('banner','background') NOT NULL,
  `file_name` varchar(64) NOT NULL,
  `created_at` int(11) NOT NULL,
  `removed_at` int(11) DEFAULT NULL,
  `removed_by` int(11) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `users_profile_images_active` (`removed_at`,`created_at`),
  KEY `users_profile_images_user` (`user_id`),
  KEY `users_profile_images_file` (`file_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_remember_families` (
  `family_id` char(36) NOT NULL,
  `user_id` int(11) NOT NULL,
  `current_version` int(11) NOT NULL DEFAULT 1,
  `created_at` int(11) NOT NULL,
  `expires_at` int(11) NOT NULL,
  `revoked` tinyint(1) NOT NULL DEFAULT 0,
  `last_ip` varchar(45) NOT NULL DEFAULT '',
  PRIMARY KEY (`family_id`),
  KEY `user_id` (`user_id`),
  KEY `expires_at` (`expires_at`),
  CONSTRAINT `fk_remember_family_user` FOREIGN KEY (`user_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_saved_searches` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `search_code` varchar(255) NOT NULL,
  `filter` varchar(255) DEFAULT NULL,
  `user_id` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_users_saved_searches_user_id` (`user_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_settings` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0 COMMENT 'WARNING: DONT HAVE YOUR CMS INSERT ANYTHING IN HERE. THE EMULATOR DOES THIS FOR YOU!',
  `credits` int(11) NOT NULL DEFAULT 0,
  `achievement_score` int(11) NOT NULL DEFAULT 0,
  `daily_respect_points` int(11) NOT NULL DEFAULT 3,
  `daily_pet_respect_points` int(11) NOT NULL DEFAULT 3,
  `respects_given` int(11) NOT NULL DEFAULT 0,
  `respects_received` int(11) NOT NULL DEFAULT 0,
  `safety_locked` enum('0','1') NOT NULL DEFAULT '0',
  `modtool_window_x` int(11) NOT NULL DEFAULT 0,
  `modtool_window_y` int(11) NOT NULL DEFAULT 0,
  `modtool_window_width` int(11) NOT NULL DEFAULT 0,
  `modtool_window_height` int(11) NOT NULL DEFAULT 0,
  `guild_id` int(11) NOT NULL DEFAULT 0,
  `can_change_name` enum('0','1') NOT NULL DEFAULT '0',
  `can_trade` enum('0','1') NOT NULL DEFAULT '1',
  `is_citizen` enum('0','1') NOT NULL DEFAULT '0',
  `citizen_level` int(11) NOT NULL DEFAULT 0,
  `helper_level` int(11) NOT NULL DEFAULT 0,
  `tradelock_amount` int(11) NOT NULL DEFAULT 0,
  `cfh_send` int(11) NOT NULL DEFAULT 0 COMMENT 'Amount of CFHs been send. Not include abusive.',
  `cfh_abusive` int(11) NOT NULL DEFAULT 0 COMMENT 'Amount of abusive CFHs have been send.',
  `cfh_warnings` int(11) NOT NULL DEFAULT 0 COMMENT 'Amount of warnings a user has received.',
  `cfh_bans` int(11) NOT NULL DEFAULT 0 COMMENT 'Amount of bans a user has received.',
  `block_following` enum('0','1') NOT NULL DEFAULT '0',
  `block_friendrequests` enum('0','1') NOT NULL DEFAULT '0',
  `hide_online` enum('0','1') NOT NULL DEFAULT '0',
  `hide_profile` enum('0','1') NOT NULL DEFAULT '0',
  `block_roominvites` enum('0','1') NOT NULL DEFAULT '0',
  `volume_system` int(11) NOT NULL DEFAULT 100,
  `volume_furni` int(11) NOT NULL DEFAULT 100,
  `volume_trax` int(11) NOT NULL DEFAULT 100,
  `old_chat` enum('0','1') NOT NULL DEFAULT '0',
  `block_camera_follow` enum('0','1') NOT NULL DEFAULT '0',
  `chat_color` int(11) NOT NULL DEFAULT 0,
  `home_room` int(11) NOT NULL DEFAULT 0,
  `online_time` int(11) NOT NULL DEFAULT 0 COMMENT 'Total online time in seconds.',
  `tags` varchar(255) NOT NULL DEFAULT 'Arcturus Emulator;',
  `club_expire_timestamp` int(11) NOT NULL DEFAULT 0,
  `login_streak` int(11) NOT NULL DEFAULT 0,
  `rent_space_id` int(11) NOT NULL DEFAULT 0,
  `rent_space_endtime` int(11) NOT NULL DEFAULT 0,
  `hof_points` int(11) NOT NULL DEFAULT 0,
  `block_alerts` enum('0','1') NOT NULL DEFAULT '0',
  `talent_track_citizenship_level` int(11) NOT NULL DEFAULT -1,
  `talent_track_helpers_level` int(11) NOT NULL DEFAULT -1,
  `ignore_bots` enum('0','1') NOT NULL DEFAULT '0',
  `ignore_pets` enum('0','1') NOT NULL DEFAULT '0',
  `nux` enum('0','1') NOT NULL DEFAULT '0',
  `mute_end_timestamp` int(11) NOT NULL DEFAULT 0,
  `allow_name_change` enum('0','1') NOT NULL DEFAULT '0',
  `perk_trade` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'Defines if a player has obtained the perk TRADE. When hotel.trading.requires.perk is set to 1, this perk is required in order to trade. Perk is obtained from the talen track.',
  `forums_post_count` int(11) DEFAULT 0,
  `ui_flags` int(11) NOT NULL DEFAULT 1,
  `has_gotten_default_saved_searches` tinyint(1) NOT NULL DEFAULT 0,
  `hc_gifts_claimed` int(11) DEFAULT 0,
  `last_hc_payday` int(11) DEFAULT 0,
  `max_rooms` int(11) DEFAULT 50,
  `max_friends` int(11) DEFAULT 300,
  `builders_club_bonus_furni` int(11) NOT NULL DEFAULT 0,
  `mentions_enabled` enum('0','1') NOT NULL DEFAULT '1' COMMENT 'Receive @nick mention notifications.',
  `mass_mentions_enabled` enum('0','1') NOT NULL DEFAULT '1' COMMENT 'Receive broadcast (@all / @friends / @room) mentions.',
  `volume_soundboard` int(11) NOT NULL DEFAULT 80,
  `chat_mode` int(11) NOT NULL DEFAULT 0,
  `chat_bubble_width` int(11) NOT NULL DEFAULT 1,
  `chat_scroll_speed` int(11) NOT NULL DEFAULT 1,
  `online_indicator_preference` int(11) NOT NULL DEFAULT 0,
  `wired_whisper_disabled` enum('0','1') NOT NULL DEFAULT '0',
  `wired_menu_preferences` varchar(64) NOT NULL DEFAULT '',
  `daily_respect_replenishes` int(11) NOT NULL DEFAULT 0,
  `builders_club_furni_limit` int(11) NOT NULL DEFAULT 0,
  `volume_wired` int(11) NOT NULL DEFAULT 100,
  `group_invite_mode` tinyint(4) NOT NULL DEFAULT 0,
  `chat_font_size` int(11) NOT NULL DEFAULT -1,
  `nux_step` int(11) NOT NULL DEFAULT 1,
  `nux_reward` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `user_id` (`user_id`) USING BTREE,
  KEY `achievement_score` (`achievement_score`) USING BTREE,
  KEY `guild_id` (`guild_id`) USING BTREE,
  KEY `can_trade` (`can_trade`) USING BTREE,
  KEY `online_time` (`online_time`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_subscriptions` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) DEFAULT NULL,
  `subscription_type` varchar(255) DEFAULT NULL,
  `timestamp_start` int(10) unsigned DEFAULT NULL,
  `duration` int(10) unsigned DEFAULT NULL,
  `active` tinyint(1) DEFAULT 1,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE,
  KEY `subscription_type` (`subscription_type`) USING BTREE,
  KEY `timestamp_start` (`timestamp_start`) USING BTREE,
  KEY `active` (`active`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_target_offer_purchases` (
  `user_id` int(11) NOT NULL,
  `offer_id` int(11) NOT NULL,
  `state` int(11) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 0,
  `last_purchase` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `use_id` (`user_id`,`offer_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_wordfilter` (
  `user_id` int(11) NOT NULL,
  `word` varchar(64) NOT NULL,
  PRIMARY KEY (`user_id`,`word`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `voucher_history` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `voucher_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_voucher_history_voucher_id` (`voucher_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `vouchers` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(10) NOT NULL,
  `credits` int(11) NOT NULL DEFAULT 0,
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `catalog_item_id` int(11) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 1,
  `limit` int(11) NOT NULL DEFAULT -1,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `wordfilter` (
  `key` varchar(256) NOT NULL COMMENT 'The word to filter.',
  `replacement` varchar(16) NOT NULL COMMENT 'What the word should be replaced with.',
  `hide` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'Wether the whole message that contains this word should be hidden from being displayed.',
  `report` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'Wether the message should be reported as auto-report to the moderators.',
  `mute` int(11) NOT NULL DEFAULT 0 COMMENT 'Time user gets muted for mentioning this word.',
  `prefix_only` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'When 1, this word only applies to custom prefixes, not to chat/motto/guild.',
  UNIQUE KEY `key` (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `room_wired_variables` (
  `room_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `value` int(11) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`,`variable_item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_wired_array_values` (
  `room_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `owner_type` tinyint(4) NOT NULL,
  `owner_id` int(11) NOT NULL,
  `logical_length` int(11) NOT NULL DEFAULT 0,
  `version` bigint(20) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`,`variable_item_id`,`owner_type`,`owner_id`),
  KEY `idx_room_wired_array_definition` (`room_id`,`variable_item_id`),
  KEY `idx_room_wired_array_owner` (`room_id`,`owner_type`,`owner_id`),
  CONSTRAINT `chk_room_wired_array_owner_type` CHECK (`owner_type` between 0 and 2),
  CONSTRAINT `chk_room_wired_array_length` CHECK (`logical_length` between 0 and 2048),
  CONSTRAINT `chk_room_wired_array_version` CHECK (`version` >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_wired_array_entries` (
  `room_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `owner_type` tinyint(4) NOT NULL,
  `owner_id` int(11) NOT NULL,
  `entry_index` int(11) NOT NULL,
  `entry_data` longtext CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL CHECK (json_valid(`entry_data`)),
  PRIMARY KEY (`room_id`,`variable_item_id`,`owner_type`,`owner_id`,`entry_index`),
  CONSTRAINT `fk_room_wired_array_entry_value` FOREIGN KEY (`room_id`, `variable_item_id`, `owner_type`, `owner_id`) REFERENCES `room_wired_array_values` (`room_id`, `variable_item_id`, `owner_type`, `owner_id`) ON DELETE CASCADE ON UPDATE CASCADE,
  CONSTRAINT `chk_room_wired_array_entry_index` CHECK (`entry_index` between 0 and 2047)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `wired_chest_items` (
  `id` int(11) NOT NULL,
  `chest_id` int(11) NOT NULL,
  `sequence` bigint(20) NOT NULL DEFAULT 0,
  `item_id` int(11) NOT NULL DEFAULT 0,
  `extra_data` varchar(1024) NOT NULL DEFAULT '',
  `wired_data` varchar(10000) NOT NULL DEFAULT '',
  `limited_data` varchar(10) NOT NULL DEFAULT '0:0',
  `guild_id` int(11) NOT NULL DEFAULT 0,
  `expires` int(11) NOT NULL DEFAULT 0,
  `allow_underpass` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_wired_chest_items_chest` (`chest_id`,`sequence`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `wired_chest_notifications` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `owner_id` int(11) NOT NULL,
  `chest_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `reason` tinyint(4) NOT NULL DEFAULT 0,
  `chest_name` varchar(64) NOT NULL DEFAULT '',
  `actor_name` varchar(64) NOT NULL DEFAULT '',
  `amount` int(11) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_wired_chest_notifications_owner` (`owner_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `wired_chest_transactions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `chest_id` int(11) NOT NULL,
  `chest_kind` tinyint(4) NOT NULL DEFAULT 0,
  `transaction_type` tinyint(4) NOT NULL DEFAULT 0,
  `source` tinyint(4) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `user_name` varchar(64) NOT NULL DEFAULT '',
  `currency_type` int(11) NOT NULL DEFAULT -1,
  `withdrawn` int(11) NOT NULL DEFAULT 0,
  `deposited` int(11) NOT NULL DEFAULT 0,
  `details` text DEFAULT NULL,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  `transaction_key` bigint(20) NOT NULL DEFAULT 0,
  `method` tinyint(4) NOT NULL DEFAULT -1,
  `definition_info` varchar(255) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`),
  KEY `idx_wired_chest_transactions_room` (`room_id`,`id`),
  KEY `idx_wired_chest_transactions_chest` (`chest_id`),
  KEY `idx_wired_chest_transactions_prune` (`room_id`,`timestamp`),
  KEY `idx_wired_chest_transactions_key` (`room_id`,`transaction_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `wired_chests` (
  `item_id` int(11) NOT NULL,
  `owner_id` int(11) NOT NULL DEFAULT 0,
  `kind` tinyint(4) NOT NULL DEFAULT 0,
  `coins` int(11) NOT NULL DEFAULT 0,
  `capacity_level` int(11) NOT NULL DEFAULT 0,
  `settings` text NOT NULL,
  PRIMARY KEY (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `wired_link_networks` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `owner_id` int(11) NOT NULL,
  `name` varchar(255) NOT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_wired_link_networks_owner` (`owner_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `wired_link_endpoints` (
  `item_id` int(11) NOT NULL,
  `network_id` int(10) unsigned DEFAULT NULL,
  `room_id` int(11) NOT NULL,
  `owner_id` int(11) NOT NULL,
  `receive_local` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`item_id`),
  UNIQUE KEY `uniq_wired_link_endpoints_network_room` (`network_id`,`room_id`),
  KEY `idx_wired_link_endpoints_owner` (`owner_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `wired_rewards_given` (
  `wired_item` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `reward_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  KEY `idx_wired_rewards_item_user_time` (`wired_item`,`user_id`,`timestamp`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `youtube_playlists` (
  `item_id` int(11) NOT NULL,
  `playlist_id` varchar(255) NOT NULL COMMENT 'YouTube playlist ID',
  `order` int(11) NOT NULL,
  UNIQUE KEY `item_id` (`item_id`,`playlist_id`,`order`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `quests` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `campaign_code` varchar(64) NOT NULL,
  `code` varchar(64) NOT NULL,
  `chain_code` varchar(64) NOT NULL DEFAULT '',
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `goal_type` varchar(32) NOT NULL,
  `goal_data` varchar(255) NOT NULL DEFAULT '',
  `goal_count` int(11) NOT NULL DEFAULT 1,
  `reward_type` int(11) NOT NULL DEFAULT 0,
  `reward_amount` int(11) NOT NULL DEFAULT 0,
  `reward_badge` varchar(32) NOT NULL DEFAULT '',
  `easy` tinyint(1) NOT NULL DEFAULT 1,
  `daily` tinyint(1) NOT NULL DEFAULT 0,
  `seasonal_seconds` int(11) NOT NULL DEFAULT 0,
  `wait_seconds` int(11) NOT NULL DEFAULT 0,
  `catalog_page_name` varchar(64) NOT NULL DEFAULT '',
  `image_version` varchar(16) NOT NULL DEFAULT '1',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `starts_at` int(11) NOT NULL DEFAULT 0,
  `ends_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `campaign_code` (`campaign_code`,`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_quests` (
  `user_id` int(11) NOT NULL,
  `quest_id` int(11) NOT NULL,
  `progress` int(11) NOT NULL DEFAULT 0,
  `accepted` tinyint(1) NOT NULL DEFAULT 0,
  `accepted_at` int(11) NOT NULL DEFAULT 0,
  `completed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`quest_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `daily_tasks` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(64) NOT NULL,
  `goal_type` varchar(32) NOT NULL,
  `goal_data` varchar(255) NOT NULL DEFAULT '',
  `required_repeats` int(11) NOT NULL DEFAULT 1,
  `is_bonus` tinyint(1) NOT NULL DEFAULT 0,
  `reward_type` varchar(32) NOT NULL DEFAULT 'duckets',
  `reward_extra` varchar(255) NOT NULL DEFAULT '',
  `reward_amount` int(11) NOT NULL DEFAULT 0,
  `catalog_name` varchar(64) NOT NULL DEFAULT '',
  `image_version` varchar(16) NOT NULL DEFAULT '1',
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_daily_tasks_code` (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_daily_tasks` (
  `user_id` int(11) NOT NULL,
  `task_id` int(11) NOT NULL,
  `task_day` date NOT NULL,
  `repeats` int(11) NOT NULL DEFAULT 0,
  `status` tinyint(4) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`task_id`,`task_day`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `reward_tracks` (
  `id` varchar(64) NOT NULL,
  `theme` varchar(64) NOT NULL DEFAULT 'blue',
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `starts_at` int(11) NOT NULL DEFAULT 0,
  `ends_at` int(11) NOT NULL DEFAULT 0,
  `has_premium` tinyint(1) NOT NULL DEFAULT 0,
  `premium_task_points_boost` double NOT NULL DEFAULT 0,
  `premium_instant_points` int(11) NOT NULL DEFAULT 0,
  `premium_cost_diamonds` int(11) NOT NULL DEFAULT 0,
  `premium_cost_credits` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `created_ms` bigint(20) NOT NULL DEFAULT 0,
  `campaign_code` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `reward_track_tasks` (
  `track_id` varchar(64) NOT NULL,
  `id` varchar(64) NOT NULL,
  `action_type` varchar(64) NOT NULL,
  `parameter` varchar(255) NOT NULL DEFAULT '',
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`track_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `reward_track_task_levels` (
  `track_id` varchar(64) NOT NULL,
  `task_id` varchar(64) NOT NULL,
  `level` int(11) NOT NULL,
  `required_count` int(11) NOT NULL DEFAULT 1,
  `points_reward` int(11) NOT NULL DEFAULT 0,
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`track_id`,`task_id`,`level`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `reward_track_prizes` (
  `track_id` varchar(64) NOT NULL,
  `id` varchar(64) NOT NULL,
  `required_points` int(11) NOT NULL DEFAULT 0,
  `product_item_type_id` int(11) NOT NULL DEFAULT 0,
  `reward_type` varchar(32) NOT NULL DEFAULT 'duckets',
  `extra_params` varchar(255) NOT NULL DEFAULT '',
  `reward_amount` int(11) NOT NULL DEFAULT 0,
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`track_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `reward_track_texts` (
  `track_id` varchar(64) NOT NULL,
  `text_key` varchar(128) NOT NULL,
  `value` varchar(1000) NOT NULL DEFAULT '',
  PRIMARY KEY (`track_id`,`text_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_reward_tracks` (
  `user_id` int(11) NOT NULL,
  `track_id` varchar(64) NOT NULL,
  `points` int(11) NOT NULL DEFAULT 0,
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`track_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_reward_track_tasks` (
  `user_id` int(11) NOT NULL,
  `track_id` varchar(64) NOT NULL,
  `task_id` varchar(64) NOT NULL,
  `progress_count` int(11) NOT NULL DEFAULT 0,
  `peak_count` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`track_id`,`task_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_reward_track_prizes` (
  `user_id` int(11) NOT NULL,
  `track_id` varchar(64) NOT NULL,
  `prize_id` varchar(64) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`track_id`,`prize_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `marketplace_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `price` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `sold_timestamp` int(11) NOT NULL DEFAULT 0,
  `state` int(11) NOT NULL DEFAULT 1,
  `seller_claimed` tinyint(1) NOT NULL DEFAULT 0,
  `nft` tinyint(1) NOT NULL DEFAULT 0,
  `recipient_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `itemdata` (`item_id`,`user_id`) USING BTREE,
  KEY `price` (`price`) USING BTREE,
  KEY `time` (`timestamp`,`sold_timestamp`) USING BTREE,
  KEY `idx_marketplace_items_user_id` (`user_id`,`id`),
  KEY `idx_marketplace_items_state_timestamp_price` (`state`,`timestamp`,`price`),
  KEY `idx_marketplace_items_state_sold_timestamp` (`state`,`sold_timestamp`),
  KEY `idx_marketplace_items_recipient` (`recipient_id`,`state`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_marketplace_tokens` (
  `user_id` int(11) NOT NULL,
  `tokens` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `crafting_altars_recipes` (
  `altar_id` int(11) NOT NULL,
  `recipe_id` int(11) NOT NULL,
  UNIQUE KEY `altar_id` (`altar_id`,`recipe_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `crafting_recipes` (
  `id` int(11) NOT NULL,
  `product_name` varchar(64) NOT NULL COMMENT 'WARNING! This field must match a entry in your productdata or crafting WILL NOT WORK!',
  `reward` int(11) NOT NULL,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `achievement` varchar(255) NOT NULL DEFAULT '',
  `secret` enum('0','1') NOT NULL DEFAULT '0',
  `limited` enum('0','1') NOT NULL DEFAULT '0',
  `remaining` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `name` (`product_name`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `crafting_recipes_ingredients` (
  `recipe_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `amount` int(11) NOT NULL DEFAULT 1
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_recipes` (
  `user_id` int(11) NOT NULL,
  `recipe` int(11) NOT NULL,
  UNIQUE KEY `user_id` (`user_id`,`recipe`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `items_presents` (
  `item_id` int(11) NOT NULL,
  `base_item_reward` int(11) NOT NULL,
  KEY `idx_items_presents_item_id` (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `recycler_prizes` (
  `rarity` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `chat_style_id` int(11) NOT NULL DEFAULT 0
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `collectible_avatar_outfits` (
  `product_code` varchar(64) NOT NULL,
  `figure` varchar(255) NOT NULL,
  `gender` char(1) NOT NULL DEFAULT 'M',
  `contract_key` varchar(32) NOT NULL DEFAULT 'habbo:avatar',
  PRIMARY KEY (`product_code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_claim_assets` (
  `claim_key` varchar(96) NOT NULL,
  `asset_id` bigint(20) NOT NULL,
  `user_id` int(11) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`claim_key`,`asset_id`),
  KEY `idx_collectible_claim_assets_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_collections` (
  `collection_id` varchar(64) NOT NULL,
  `name` varchar(100) NOT NULL DEFAULT '',
  `completion_xp` int(11) NOT NULL DEFAULT 0,
  `reward_product_code` varchar(64) DEFAULT NULL,
  `bonus_product_code` varchar(64) DEFAULT NULL,
  `bonus_start` int(11) NOT NULL DEFAULT 0,
  `bonus_end` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`collection_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_level_rewards` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `min_level` int(11) NOT NULL DEFAULT 1,
  `product_code` varchar(64) NOT NULL,
  `claim_limit` int(11) NOT NULL DEFAULT 1,
  `valid_from` int(11) NOT NULL DEFAULT 0,
  `valid_to` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_mint_token_offers` (
  `offer_id` int(11) NOT NULL AUTO_INCREMENT,
  `product_code` varchar(64) NOT NULL DEFAULT '',
  `silver_price` int(11) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 1,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`offer_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_mintables` (
  `item_id` int(11) NOT NULL,
  `product_code` varchar(64) NOT NULL,
  `price` int(11) NOT NULL DEFAULT 1,
  `start_time` int(11) NOT NULL DEFAULT 0,
  `end_time` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_products` (
  `product_code` varchar(64) NOT NULL,
  `product_type` smallint(6) NOT NULL DEFAULT 1,
  `item_type_id` varchar(64) NOT NULL DEFAULT '',
  `score` int(11) NOT NULL DEFAULT 0,
  `rarity` varchar(16) NOT NULL DEFAULT 'common',
  `pet_figure` varchar(64) NOT NULL DEFAULT '',
  `figure_set_ids` varchar(255) NOT NULL DEFAULT '',
  `collection_id` varchar(64) DEFAULT NULL,
  `emerald_price` int(11) NOT NULL DEFAULT 0,
  `shop_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `mint_limit` int(11) NOT NULL DEFAULT -1,
  `minted_count` int(11) NOT NULL DEFAULT 0,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`product_code`),
  KEY `idx_collectible_products_collection` (`collection_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `collectible_reward_boxes` (
  `item_id` int(11) NOT NULL,
  `product_code` varchar(64) NOT NULL,
  `weight` int(11) NOT NULL DEFAULT 1,
  PRIMARY KEY (`item_id`,`product_code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_collectible_claims` (
  `user_id` int(11) NOT NULL,
  `claim_key` varchar(96) NOT NULL,
  `claimed_amount` int(11) NOT NULL DEFAULT 0,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`claim_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_collectible_outfits` (
  `user_id` int(11) NOT NULL,
  `asset_id` bigint(20) NOT NULL,
  `fallback_figure` varchar(255) NOT NULL DEFAULT '',
  `fallback_gender` char(1) NOT NULL DEFAULT 'M',
  `worn_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_collectibles` (
  `asset_id` bigint(20) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `product_code` varchar(64) NOT NULL,
  `serial` int(11) NOT NULL DEFAULT 0,
  `source` varchar(16) NOT NULL DEFAULT 'admin',
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`asset_id`),
  KEY `idx_users_collectibles_user` (`user_id`),
  KEY `idx_users_collectibles_product` (`product_code`,`serial`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_collector_stats` (
  `user_id` int(11) NOT NULL,
  `highest_score` int(11) NOT NULL DEFAULT 0,
  `mint_tokens` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `logs_soundboard` (
  `id` bigint(20) NOT NULL AUTO_INCREMENT,
  `staff_user_id` int(11) NOT NULL,
  `action` varchar(16) NOT NULL,
  `sound_id` int(11) DEFAULT NULL,
  `before_snapshot` mediumtext DEFAULT NULL,
  `after_snapshot` mediumtext DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  KEY `idx_logs_soundboard_staff_created` (`staff_user_id`,`created_at`),
  KEY `idx_logs_soundboard_sound_created` (`sound_id`,`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `soundboard_sounds` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(64) NOT NULL DEFAULT '',
  `classname` varchar(64) DEFAULT NULL,
  `url` varchar(255) NOT NULL DEFAULT '',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `min_rank` int(11) NOT NULL DEFAULT 1,
  `cooldown_seconds` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_soundboard_sounds_classname` (`classname`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `polls_answers` (
  `poll_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `question_id` int(11) NOT NULL,
  `answer` varchar(255) NOT NULL,
  UNIQUE KEY `unique_index` (`poll_id`,`user_id`,`question_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `polls_questions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `parent_id` int(11) NOT NULL DEFAULT 0,
  `poll_id` int(11) NOT NULL,
  `order` int(11) NOT NULL,
  `question` varchar(255) NOT NULL,
  `type` int(11) NOT NULL DEFAULT 2,
  `min_selections` int(11) NOT NULL DEFAULT 1,
  `options` varchar(255) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `polls` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `title` varchar(255) NOT NULL DEFAULT 'Hey! We''d appreciate it if you could take some time to answer these questions. It will help improve our hotel.',
  `thanks_message` varchar(255) NOT NULL,
  `reward_badge` varchar(10) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `livecam_rooms` (
  `room_id` int(11) NOT NULL,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`room_id`),
  KEY `livecam_rooms_order` (`enabled`,`sort_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;
CREATE TABLE `wheel_prizes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `type` varchar(16) NOT NULL DEFAULT 'nothing',
  `value` varchar(64) NOT NULL DEFAULT '',
  `amount` int(11) NOT NULL DEFAULT 1,
  `points_type` int(11) NOT NULL DEFAULT 5,
  `weight` int(11) NOT NULL DEFAULT 1,
  `label` varchar(64) NOT NULL DEFAULT '',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `wheel_recent_wins` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `username` varchar(64) NOT NULL DEFAULT '',
  `look` varchar(255) NOT NULL DEFAULT '',
  `prize_label` varchar(64) NOT NULL DEFAULT '',
  `won_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `wheel_user_state` (
  `user_id` int(11) NOT NULL,
  `free_spins` int(11) NOT NULL DEFAULT 0,
  `extra_spins` int(11) NOT NULL DEFAULT 0,
  `last_reset` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `users_wardrobe` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `slot_id` int(11) NOT NULL DEFAULT 0,
  `look` varchar(256) NOT NULL,
  `gender` enum('M','F') NOT NULL DEFAULT 'F',
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_users_wardrobe_user_slot` (`user_id`,`slot_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `custom_nick_icons_catalog` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `icon_key` varchar(50) NOT NULL,
  `display_name` varchar(100) NOT NULL DEFAULT '',
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_icon_key` (`icon_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `custom_prefixes_catalog` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `display_name` varchar(100) NOT NULL DEFAULT '',
  `text` varchar(50) NOT NULL,
  `color` varchar(255) NOT NULL DEFAULT '#FFFFFF',
  `icon` varchar(50) NOT NULL DEFAULT '',
  `effect` varchar(50) NOT NULL DEFAULT '',
  `font` varchar(50) NOT NULL DEFAULT '',
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `custom_prefix_blacklist` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `word` varchar(100) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_word` (`word`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `custom_prefix_settings` (
  `key_name` varchar(100) NOT NULL,
  `value` varchar(255) NOT NULL,
  PRIMARY KEY (`key_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `infostand_backgrounds` (
  `id` int(11) NOT NULL,
  `category` enum('background','stand','overlay','card','border','banner','accent') NOT NULL,
  `min_rank` int(11) NOT NULL DEFAULT 0,
  `is_hc_only` tinyint(1) NOT NULL DEFAULT 0,
  `is_ambassador_only` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`,`category`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `nux_gifts` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `type` enum('item','room') NOT NULL DEFAULT 'item',
  `value` varchar(32) NOT NULL COMMENT 'If type item then items.item_name. If type room then room id to copy.',
  `image` varchar(256) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=4 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `habbicon_collections` (
  `id` int(11) NOT NULL,
  `name` varchar(100) NOT NULL,
  `reward_id` int(11) NOT NULL DEFAULT 0,
  `cost_credits` int(10) unsigned NOT NULL DEFAULT 0,
  `cost_points` int(10) unsigned NOT NULL DEFAULT 0,
  `points_type` int(10) unsigned NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `habbicons` (
  `id` int(11) NOT NULL,
  `collection_id` int(11) NOT NULL,
  `name` varchar(100) NOT NULL,
  `cost_credits` int(10) unsigned NOT NULL DEFAULT 0,
  `cost_points` int(10) unsigned NOT NULL DEFAULT 0,
  `points_type` int(10) unsigned NOT NULL DEFAULT 0,
  `available` tinyint(1) NOT NULL DEFAULT 1,
  `default_owned` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `collection_id` (`collection_id`),
  CONSTRAINT `fk_habbicons_collection` FOREIGN KEY (`collection_id`) REFERENCES `habbicon_collections` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_habbicons` (
  `user_id` int(11) NOT NULL,
  `habbicon_id` int(11) NOT NULL,
  `state` tinyint(4) NOT NULL DEFAULT 2,
  `unseen` tinyint(1) NOT NULL DEFAULT 0,
  `last_used` bigint(20) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`habbicon_id`),
  KEY `recent` (`user_id`,`last_used`),
  KEY `users_habbicons_ibfk_1` (`habbicon_id`),
  CONSTRAINT `fk_users_habbicons_habbicon` FOREIGN KEY (`habbicon_id`) REFERENCES `habbicons` (`id`),
  CONSTRAINT `CONSTRAINT_1` CHECK (`state` in (1,2,3))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `habbo_mentions` (
  `id`               INT(11)       NOT NULL AUTO_INCREMENT,
  `target_user_id`   INT(11)       NOT NULL,
  `sender_user_id`   INT(11)       NOT NULL,
  `sender_username`  VARCHAR(64)   NOT NULL DEFAULT '',
  `room_id`          INT(11)       NOT NULL DEFAULT 0,
  `room_name`        VARCHAR(64)   NOT NULL DEFAULT '',
  `message`          VARCHAR(255)  NOT NULL DEFAULT '',
  `mention_type`     TINYINT(1)    NOT NULL DEFAULT 0  COMMENT '0 = direct (@nick), 1 = broadcast (@all/@friends/@room)',
  `timestamp`        INT(11)       NOT NULL DEFAULT 0,
  `read`             TINYINT(1)    NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_target_id`        (`target_user_id`, `id`),
  KEY `idx_target_unread`    (`target_user_id`, `read`),
  KEY `idx_target_timestamp` (`target_user_id`, `timestamp`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `hotelview_landing_settings` (
    `id` TINYINT UNSIGNED NOT NULL,
    `background_url` VARCHAR(512) NOT NULL DEFAULT '',
    `left_url` VARCHAR(512) NOT NULL DEFAULT '',
    `right_url` VARCHAR(512) NOT NULL DEFAULT '',
    `drape_url` VARCHAR(512) NOT NULL DEFAULT '',
    `left_x` INT NOT NULL DEFAULT -1,
    `left_y` INT NOT NULL DEFAULT -1,
    `right_x` INT NOT NULL DEFAULT -1,
    `right_y` INT NOT NULL DEFAULT -1,
    `drape_x` INT NOT NULL DEFAULT -1,
    `drape_y` INT NOT NULL DEFAULT -1,
    `hall_of_fame_x` INT NOT NULL DEFAULT -1,
    `hall_of_fame_y` INT NOT NULL DEFAULT -1,
    `hall_of_fame_enabled` TINYINT(1) NOT NULL DEFAULT 0,
    `hall_of_fame_mode` VARCHAR(32) NOT NULL DEFAULT 'latest_registered',
    `hall_of_fame_currency_type` INT NOT NULL DEFAULT 0,
    `background_under_toolbar` TINYINT(1) NOT NULL DEFAULT 1,
    `christmas_enabled` TINYINT(1) NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `hotelview_landing_slots` (
    `id` TINYINT UNSIGNED NOT NULL,
    `enabled` TINYINT(1) NOT NULL DEFAULT 1,
    `type` VARCHAR(48) NOT NULL DEFAULT 'promotion',
    `title` VARCHAR(100) NOT NULL DEFAULT '',
    `body` VARCHAR(500) NOT NULL DEFAULT '',
    `image_url` VARCHAR(512) NOT NULL DEFAULT '',
    `button_text` VARCHAR(100) NOT NULL DEFAULT '',
    `link` VARCHAR(512) NOT NULL DEFAULT '',
    `progress` TINYINT UNSIGNED NOT NULL DEFAULT 0,
    `progress_label` VARCHAR(100) NOT NULL DEFAULT '',
    `config_json` TEXT NOT NULL,
    PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `hotelview_landing_votes` (
    `slot_id` TINYINT UNSIGNED NOT NULL,
    `user_id` INT UNSIGNED NOT NULL,
    `option_id` TINYINT UNSIGNED NOT NULL,
    PRIMARY KEY (`slot_id`, `user_id`),
    KEY `hotelview_landing_votes_option` (`slot_id`, `option_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `hotelview_news` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `title` varchar(100) NOT NULL,
  `text` varchar(500) NOT NULL,
  `button_text` varchar(50) NOT NULL,
  `button_type` enum('client','web') NOT NULL DEFAULT 'web',
  `button_link` varchar(200) NOT NULL,
  `image` varchar(200) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `community_goals` (
    `id` INT NOT NULL AUTO_INCREMENT,
    `code` VARCHAR(64) NOT NULL,
    `enabled` TINYINT(1) NOT NULL DEFAULT 1,
    `active` TINYINT(1) NOT NULL DEFAULT 0,
    `total_score` INT NOT NULL DEFAULT 0,
    `level_thresholds` VARCHAR(255) NOT NULL DEFAULT '',
    `reward_user_limits` VARCHAR(255) NOT NULL DEFAULT '',
    `vote_options` VARCHAR(255) NOT NULL DEFAULT '',
    `expires_at` INT NOT NULL DEFAULT 0,
    PRIMARY KEY (`id`),
    UNIQUE KEY `code` (`code`),
    KEY `active` (`active`, `enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `community_goal_contributions` (
    `goal_id` INT NOT NULL,
    `user_id` INT NOT NULL,
    `score` INT NOT NULL DEFAULT 0,
    `updated_at` INT NOT NULL DEFAULT 0,
    PRIMARY KEY (`goal_id`, `user_id`),
    KEY `score` (`goal_id`, `score`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `community_goal_votes` (
    `goal_id` INT NOT NULL,
    `user_id` INT NOT NULL,
    `option_id` INT NOT NULL,
    `voted_at` INT NOT NULL DEFAULT 0,
    PRIMARY KEY (`goal_id`, `user_id`),
    KEY `option_id` (`goal_id`, `option_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `community_goal_rewards_claimed` (
    `goal_code` VARCHAR(64) NOT NULL,
    `user_id` INT NOT NULL,
    `claimed_at` INT NOT NULL DEFAULT 0,
    PRIMARY KEY (`goal_code`, `user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `community_goal_prizes` (
    `goal_id` INT NOT NULL,
    `prize_level` INT NOT NULL,
    `reward_code` VARCHAR(100) NOT NULL DEFAULT '',
    `is_badge` TINYINT(1) NOT NULL DEFAULT 0,
    `localized_name` VARCHAR(100) NOT NULL DEFAULT '',
    `trophy_inscription` VARCHAR(255) NOT NULL DEFAULT '',
    PRIMARY KEY (`goal_id`, `prize_level`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `calendar_campaigns` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL DEFAULT '',
  `image` varchar(255) NOT NULL DEFAULT '',
  `start_timestamp` int(11) NOT NULL DEFAULT 0,
  `total_days` int(11) NOT NULL DEFAULT 30,
  `lock_expired` enum('1','0') NOT NULL DEFAULT '1',
  `enabled` enum('1','0') NOT NULL DEFAULT '1',
  UNIQUE KEY `id` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `calendar_rewards` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `campaign_id` int(11) NOT NULL DEFAULT 0,
  `day` int(11) DEFAULT NULL,
  `product_name` varchar(128) NOT NULL DEFAULT '',
  `custom_image` varchar(128) NOT NULL DEFAULT '',
  `credits` int(11) NOT NULL DEFAULT 0,
  `pixels` int(11) NOT NULL DEFAULT 0,
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `badge` varchar(25) NOT NULL DEFAULT '',
  `item_id` int(11) NOT NULL DEFAULT 0,
  `subscription_type` varchar(128) DEFAULT '',
  `subscription_days` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_calendar_rewards_campaign_id` (`campaign_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `calendar_rewards_claimed` (
  `user_id` int(11) NOT NULL,
  `campaign_id` int(11) NOT NULL DEFAULT 0,
  `day` int(11) NOT NULL,
  `reward_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  UNIQUE KEY `uq_calendar_rewards_claimed_day` (`user_id`,`campaign_id`,`day`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_earnings_claims` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `category` varchar(64) NOT NULL,
  `period_key` varchar(32) NOT NULL,
  `claimed_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `users_earnings_claims_unique_period` (`user_id`,`category`,`period_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_wired_earnings` (
  `user_id` int(11) NOT NULL,
  `category` varchar(32) NOT NULL,
  `credits` int(11) NOT NULL DEFAULT 0,
  `updated_at` timestamp NOT NULL DEFAULT current_timestamp() ON UPDATE current_timestamp(),
  PRIMARY KEY (`user_id`,`category`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `hot_looks` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `gender` char(1) NOT NULL DEFAULT 'M',
  `figure` varchar(255) NOT NULL,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `gender_enabled` (`gender`,`enabled`,`sort_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_discord_settings` (
  `user_id` int(11) NOT NULL,
  `preference_version` int(11) NOT NULL DEFAULT 0,
  `show_habbo` enum('0','1') NOT NULL DEFAULT '1',
  `share_activity` enum('0','1') NOT NULL DEFAULT '1',
  `hide_in_hidden_rooms` enum('0','1') NOT NULL DEFAULT '1',
  `allow_joining` enum('0','1') NOT NULL DEFAULT '1',
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `special_items_free_claims` (
  `claim_id` varchar(64) NOT NULL,
  `item_id` int(11) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `starts_at` int(11) NOT NULL DEFAULT 0,
  `ends_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`claim_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `special_items_free_claim_choices` (
  `claim_id` varchar(64) NOT NULL,
  `choice` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `pet_type` int(11) NOT NULL DEFAULT -1,
  `pet_breed` int(11) NOT NULL DEFAULT 0,
  `pet_name` varchar(32) NOT NULL DEFAULT '',
  `badge_code` varchar(32) NOT NULL DEFAULT '',
  PRIMARY KEY (`claim_id`,`choice`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_special_item_claims` (
  `user_id` int(11) NOT NULL,
  `claim_id` varchar(64) NOT NULL,
  `item_id` int(11) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`claim_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_raid_protection` (
  `room_id` int(11) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 0,
  `sensitivity` tinyint(4) NOT NULL DEFAULT 1,
  `action_type` tinyint(4) NOT NULL DEFAULT 0,
  `ban_duration` int(11) NOT NULL DEFAULT 3600,
  `guard_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `guard_duration` int(11) NOT NULL DEFAULT 900,
  `guard_sensitivity` tinyint(4) NOT NULL DEFAULT 1,
  `last_raid_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `room_raid_incidents` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `protection_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `sensitivity` tinyint(4) NOT NULL DEFAULT 1,
  `action_type` tinyint(4) NOT NULL DEFAULT 0,
  `trigger_type` varchar(16) NOT NULL DEFAULT 'entry',
  `started_at` int(11) NOT NULL,
  `ended_at` int(11) NOT NULL DEFAULT 0,
  `participants` int(11) NOT NULL DEFAULT 0,
  `actioned_users` int(11) NOT NULL DEFAULT 0,
  `blocked_entries` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_room_raid_incidents_room` (`room_id`,`started_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `users_soundtracks` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `soundtrack_id` int(11) NOT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_users_soundtracks_soundtrack` (`soundtrack_id`),
  KEY `idx_users_soundtracks_user_id` (`user_id`, `id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb3 COLLATE=utf8mb3_general_ci;

CREATE TABLE `catalog_id_sequences` (
  `entity_type` enum('PAGE','OFFER') NOT NULL,
  `catalog_type` enum('NORMAL','BUILDER') NOT NULL,
  `next_id` bigint(20) NOT NULL,
  PRIMARY KEY (`entity_type`,`catalog_type`),
  CONSTRAINT `chk_catalog_id_sequences_positive` CHECK (`next_id` > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `catalog_manager_history` (
  `id` bigint(20) NOT NULL AUTO_INCREMENT,
  `revision` bigint(20) NOT NULL,
  `actor_id` int(11) NOT NULL,
  `operation_id` varchar(96) DEFAULT NULL,
  `request_fingerprint` char(64) DEFAULT NULL,
  `summary` varchar(255) NOT NULL,
  `source` enum('UI','JSONC','SQL','RESTORE','UNDO') NOT NULL,
  `changes_json` longtext NOT NULL,
  `created_at` timestamp(3) NOT NULL DEFAULT current_timestamp(3),
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_catalog_manager_history_revision` (`revision`),
  UNIQUE KEY `uq_catalog_manager_history_operation` (`actor_id`,`operation_id`),
  KEY `idx_catalog_manager_history_created` (`created_at`,`id`),
  CONSTRAINT `chk_catalog_manager_history_changes_json` CHECK (json_valid(`changes_json`))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `catalog_manager_state` (
  `singleton_id` tinyint(4) NOT NULL,
  `revision` bigint(20) NOT NULL DEFAULT 0,
  `updated_at` timestamp(3) NOT NULL DEFAULT current_timestamp(3) ON UPDATE current_timestamp(3),
  PRIMARY KEY (`singleton_id`),
  CONSTRAINT `chk_catalog_manager_state_singleton` CHECK (`singleton_id` = 1),
  CONSTRAINT `chk_catalog_manager_state_revision` CHECK (`revision` >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `furnidata_edit_log` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `classname` varchar(255) NOT NULL,
  `action` enum('edit','revert','create') NOT NULL DEFAULT 'edit',
  `old_name` varchar(256) NOT NULL DEFAULT '',
  `new_name` varchar(256) NOT NULL DEFAULT '',
  `old_description` varchar(256) NOT NULL DEFAULT '',
  `new_description` varchar(256) NOT NULL DEFAULT '',
  `timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_classname` (`classname`),
  KEY `idx_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

CREATE TABLE `wired_emulator_settings` (
  `key` varchar(191) NOT NULL,
  `value` mediumtext NOT NULL,
  `comment` mediumtext NOT NULL,
  PRIMARY KEY (`key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `emulator_api` (
  `key` varchar(191) NOT NULL,
  `value` text DEFAULT NULL,
  `comment` text DEFAULT NULL,
  PRIMARY KEY (`key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `user_custom_badge` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `badge_id` varchar(64) NOT NULL,
  `badge_name` varchar(64) NOT NULL DEFAULT '',
  `badge_description` varchar(255) NOT NULL DEFAULT '',
  `date_created` int(11) NOT NULL DEFAULT 0,
  `date_edit` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `badge_id` (`badge_id`),
  KEY `user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `users_custom_badge_settings` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `badge_path` varchar(255) NOT NULL DEFAULT '/var/www/gamedata/c_images/album1584',
  `badge_url` varchar(255) NOT NULL DEFAULT '/gamedata/c_images/album1584',
  `price_badge` int(11) NOT NULL DEFAULT 0,
  `currency_type` int(11) NOT NULL DEFAULT -1,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

CREATE TABLE `treasure_hunts` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(64) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `required_level` int(11) NOT NULL DEFAULT 0,
  `required_level_paying` int(11) NOT NULL DEFAULT 0,
  `reward_badge` varchar(64) NOT NULL DEFAULT '',
  `reward_item_id` int(11) NOT NULL DEFAULT 0,
  `reward_points` int(11) NOT NULL DEFAULT 0,
  `reward_points_type` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `code` (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `treasure_hunt_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `hunt_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `item_id` int(11) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  UNIQUE KEY `item_id` (`item_id`),
  KEY `hunt_id` (`hunt_id`,`enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `treasure_hunt_finds` (
  `hunt_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `found_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`hunt_id`,`user_id`,`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `treasure_hunt_progress` (
  `hunt_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `steps_completed` int(11) NOT NULL DEFAULT 0,
  `completed` tinyint(1) NOT NULL DEFAULT 0,
  `completed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`hunt_id`,`user_id`),
  KEY `completed` (`hunt_id`,`completed`,`completed_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

CREATE TABLE `users_pending_rewards` (
  `operation_id` varchar(96) NOT NULL,
  `user_id` int(11) NOT NULL,
  `reward_type` varchar(32) NOT NULL,
  `reward_extra` varchar(255) NOT NULL DEFAULT '',
  `reward_amount` int(11) NOT NULL DEFAULT 1,
  `attempts` int(11) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`operation_id`),
  KEY `idx_users_pending_rewards_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `campaign_schedule` (
  `code` varchar(64) NOT NULL,
  `name` varchar(100) NOT NULL DEFAULT '',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `starts_at` int(11) NOT NULL DEFAULT 0,
  `ends_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

CREATE TABLE `users_reserved_names` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `name` varchar(32) NOT NULL,
  `reserved_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_users_reserved_names_name` (`name`),
  KEY `idx_users_reserved_names_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;
