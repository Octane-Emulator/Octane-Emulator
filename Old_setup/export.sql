-- --------------------------------------------------------
-- Host:                         192.168.0.9
-- Server versie:                12.3.4-MariaDB-ubu2604 - mariadb.org binary distribution
-- Server OS:                    debian-linux-gnu
-- HeidiSQL Versie:              12.10.0.7000
-- --------------------------------------------------------

/*!40101 SET @OLD_CHARACTER_SET_CLIENT=@@CHARACTER_SET_CLIENT */;
/*!40101 SET NAMES utf8 */;
/*!50503 SET NAMES utf8mb4 */;
/*!40103 SET @OLD_TIME_ZONE=@@TIME_ZONE */;
/*!40103 SET TIME_ZONE='+00:00' */;
/*!40014 SET @OLD_FOREIGN_KEY_CHECKS=@@FOREIGN_KEY_CHECKS, FOREIGN_KEY_CHECKS=0 */;
/*!40101 SET @OLD_SQL_MODE=@@SQL_MODE, SQL_MODE='NO_AUTO_VALUE_ON_ZERO' */;
/*!40111 SET @OLD_SQL_NOTES=@@SQL_NOTES, SQL_NOTES=0 */;

-- Structuur van  tabel develop.achievements wordt geschreven
DROP TABLE IF EXISTS `achievements`;
CREATE TABLE IF NOT EXISTS `achievements` (
  `id` int(10) NOT NULL AUTO_INCREMENT,
  `name` varchar(64) NOT NULL DEFAULT 'ACH_',
  `category` enum('identity','explore','music','social','games','room_builder','pets','tools','events','other','test','invisible','misc','archive','wired_games') NOT NULL DEFAULT 'identity',
  `level` int(11) NOT NULL DEFAULT 1,
  `reward_amount` int(11) NOT NULL DEFAULT 100,
  `reward_type` int(2) NOT NULL DEFAULT 0,
  `points` int(11) DEFAULT 10,
  `progress_needed` int(11) NOT NULL DEFAULT 1,
  `state` smallint(6) NOT NULL DEFAULT 1,
  `display_method` int(11) NOT NULL DEFAULT 0,
  `subcategory` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`name`,`level`) USING BTREE,
  UNIQUE KEY `id` (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=1588 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.achievements_talents wordt geschreven
DROP TABLE IF EXISTS `achievements_talents`;
CREATE TABLE IF NOT EXISTS `achievements_talents` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `type` enum('citizenship','helper') NOT NULL DEFAULT 'citizenship',
  `level` int(11) NOT NULL DEFAULT 0,
  `achievement_ids` varchar(100) NOT NULL DEFAULT '',
  `achievement_levels` varchar(100) NOT NULL DEFAULT '',
  `reward_furni` varchar(100) NOT NULL DEFAULT '',
  `reward_perks` varchar(100) NOT NULL DEFAULT '',
  `reward_badges` varchar(100) NOT NULL DEFAULT '',
  `reward_hc_days` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=15 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.achievement_resolutions wordt geschreven
DROP TABLE IF EXISTS `achievement_resolutions`;
CREATE TABLE IF NOT EXISTS `achievement_resolutions` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.banned_usernames wordt geschreven
DROP TABLE IF EXISTS `banned_usernames`;
CREATE TABLE IF NOT EXISTS `banned_usernames` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `username` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `banned_usernames_username_unique` (`username`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.bans wordt geschreven
DROP TABLE IF EXISTS `bans`;
CREATE TABLE IF NOT EXISTS `bans` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `ip` varchar(50) NOT NULL DEFAULT '',
  `machine_id` varchar(255) NOT NULL DEFAULT '',
  `user_staff_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `ban_expire` int(32) NOT NULL DEFAULT 0,
  `ban_reason` varchar(200) NOT NULL DEFAULT '',
  `type` enum('account','ip','machine','super') NOT NULL DEFAULT 'account' COMMENT 'Account is the entry in the users table banned.\nIP is any client that connects with that IP.\nMachine is the computer that logged in.\nSuper is all of the above.',
  `cfh_topic` int(4) NOT NULL DEFAULT -1,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_bans_user_id` (`user_id`),
  KEY `idx_bans_ip` (`ip`),
  KEY `idx_bans_machine_id` (`machine_id`(64)),
  KEY `fk_bans_staff` (`user_staff_id`)
) ENGINE=InnoDB AUTO_INCREMENT=52 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.bots wordt geschreven
DROP TABLE IF EXISTS `bots`;
CREATE TABLE IF NOT EXISTS `bots` (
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
  `effect` int(3) NOT NULL DEFAULT 0,
  `bubble_id` int(3) DEFAULT 31,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`),
  KEY `idx_bots_room_id` (`room_id`),
  KEY `idx_bots_user_room` (`user_id`,`room_id`)
) ENGINE=InnoDB AUTO_INCREMENT=1513 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.bot_chat_responses wordt geschreven
DROP TABLE IF EXISTS `bot_chat_responses`;
CREATE TABLE IF NOT EXISTS `bot_chat_responses` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `bot_type` varchar(32) NOT NULL,
  `keys` varchar(255) NOT NULL COMMENT 'semicolon-separated trigger words',
  `responses` text NOT NULL COMMENT 'newline-separated replies; bot picks one at random',
  PRIMARY KEY (`id`),
  KEY `bot_type` (`bot_type`)
) ENGINE=InnoDB AUTO_INCREMENT=27 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.bot_serves wordt geschreven
DROP TABLE IF EXISTS `bot_serves`;
CREATE TABLE IF NOT EXISTS `bot_serves` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `keys` varchar(128) NOT NULL,
  `item` int(11) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=118 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.builders_club_items wordt geschreven
DROP TABLE IF EXISTS `builders_club_items`;
CREATE TABLE IF NOT EXISTS `builders_club_items` (
  `item_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`item_id`),
  KEY `idx_builders_club_items_user_id` (`user_id`),
  KEY `idx_builders_club_items_room_id` (`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.calendar_campaigns wordt geschreven
DROP TABLE IF EXISTS `calendar_campaigns`;
CREATE TABLE IF NOT EXISTS `calendar_campaigns` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL DEFAULT '',
  `image` varchar(255) NOT NULL DEFAULT '',
  `start_timestamp` int(11) NOT NULL DEFAULT 0,
  `total_days` int(11) NOT NULL DEFAULT 30,
  `lock_expired` enum('1','0') NOT NULL DEFAULT '1',
  `enabled` enum('1','0') NOT NULL DEFAULT '1',
  UNIQUE KEY `id` (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.calendar_rewards wordt geschreven
DROP TABLE IF EXISTS `calendar_rewards`;
CREATE TABLE IF NOT EXISTS `calendar_rewards` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.calendar_rewards_claimed wordt geschreven
DROP TABLE IF EXISTS `calendar_rewards_claimed`;
CREATE TABLE IF NOT EXISTS `calendar_rewards_claimed` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `campaign_id` int(11) NOT NULL DEFAULT 0,
  `day` int(11) NOT NULL,
  `reward_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uniq_crc_user_campaign_reward` (`user_id`,`campaign_id`,`reward_id`),
  UNIQUE KEY `uq_calendar_rewards_claimed_day` (`user_id`,`campaign_id`,`day`),
  KEY `idx_cal_claimed_campaign_id` (`campaign_id`),
  KEY `idx_cal_claimed_reward_id` (`reward_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.camera_competition_entries wordt geschreven
DROP TABLE IF EXISTS `camera_competition_entries`;
CREATE TABLE IF NOT EXISTS `camera_competition_entries` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `submitted_at` int(11) NOT NULL DEFAULT 0,
  `url` varchar(255) NOT NULL DEFAULT '',
  `user_id` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `user_submitted` (`user_id`,`submitted_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.camera_web wordt geschreven
DROP TABLE IF EXISTS `camera_web`;
CREATE TABLE IF NOT EXISTS `camera_web` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `timestamp` int(11) NOT NULL,
  `url` varchar(128) NOT NULL DEFAULT '',
  `visible` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=253 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_clothing wordt geschreven
DROP TABLE IF EXISTS `catalog_clothing`;
CREATE TABLE IF NOT EXISTS `catalog_clothing` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(75) NOT NULL,
  `setid` varchar(75) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=2073 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_club_offers wordt geschreven
DROP TABLE IF EXISTS `catalog_club_offers`;
CREATE TABLE IF NOT EXISTS `catalog_club_offers` (
  `id` int(11) NOT NULL,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `name` varchar(35) NOT NULL,
  `days` int(7) NOT NULL,
  `credits` int(5) NOT NULL DEFAULT 10,
  `points` int(5) NOT NULL DEFAULT 0,
  `points_type` int(3) NOT NULL DEFAULT 0,
  `type` enum('HC','VIP','BUILDERS_CLUB','BUILDERS_CLUB_ADDON') NOT NULL DEFAULT 'HC',
  `deal` enum('0','1') NOT NULL DEFAULT '0',
  `giftable` enum('0','1') NOT NULL DEFAULT '0',
  PRIMARY KEY (`id`),
  KEY `enabled` (`enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_featured_pages wordt geschreven
DROP TABLE IF EXISTS `catalog_featured_pages`;
CREATE TABLE IF NOT EXISTS `catalog_featured_pages` (
  `slot_id` int(11) NOT NULL,
  `image` varchar(70) NOT NULL DEFAULT '',
  `caption` varchar(130) NOT NULL DEFAULT '',
  `type` enum('page_name','page_id','product_name') NOT NULL DEFAULT 'page_name',
  `expire_timestamp` int(11) NOT NULL DEFAULT -1,
  `page_name` varchar(30) NOT NULL DEFAULT '',
  `page_id` int(11) NOT NULL DEFAULT 0,
  `product_name` varchar(40) NOT NULL DEFAULT '',
  PRIMARY KEY (`slot_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_id_sequences wordt geschreven
DROP TABLE IF EXISTS `catalog_id_sequences`;
CREATE TABLE IF NOT EXISTS `catalog_id_sequences` (
  `entity_type` enum('PAGE','OFFER') NOT NULL,
  `catalog_type` enum('NORMAL','BUILDER') NOT NULL,
  `next_id` bigint(20) NOT NULL,
  PRIMARY KEY (`entity_type`,`catalog_type`),
  CONSTRAINT `chk_catalog_id_sequences_positive` CHECK (`next_id` > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_items wordt geschreven
DROP TABLE IF EXISTS `catalog_items`;
CREATE TABLE IF NOT EXISTS `catalog_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_ids` varchar(666) NOT NULL,
  `page_id` int(11) NOT NULL,
  `offer_id` int(11) NOT NULL DEFAULT -1,
  `song_id` int(3) unsigned NOT NULL DEFAULT 0,
  `order_number` int(11) NOT NULL DEFAULT 99,
  `catalog_name` varchar(100) NOT NULL,
  `cost_credits` int(11) NOT NULL DEFAULT 5,
  `cost_points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(3) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 1,
  `limited_sells` int(11) NOT NULL DEFAULT 0,
  `limited_stack` int(11) NOT NULL DEFAULT 0,
  `extradata` varchar(500) DEFAULT '',
  `have_offer` enum('0','1') NOT NULL DEFAULT '1',
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  `rent_days` int(11) NOT NULL DEFAULT 0,
  `habbicon_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `page_id` (`page_id`),
  KEY `item_ids` (`item_ids`),
  CONSTRAINT `fk_catitems_page` FOREIGN KEY (`page_id`) REFERENCES `catalog_pages` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB AUTO_INCREMENT=18996 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_items_bc wordt geschreven
DROP TABLE IF EXISTS `catalog_items_bc`;
CREATE TABLE IF NOT EXISTS `catalog_items_bc` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_ids` varchar(666) NOT NULL,
  `page_id` int(11) NOT NULL,
  `catalog_name` varchar(100) NOT NULL,
  `order_number` int(11) NOT NULL DEFAULT 1,
  `extradata` varchar(500) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=1100009689 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_items_dedup_backup wordt geschreven
DROP TABLE IF EXISTS `catalog_items_dedup_backup`;
CREATE TABLE IF NOT EXISTS `catalog_items_dedup_backup` (
  `id` int(11) NOT NULL DEFAULT 0,
  `item_ids` varchar(666) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL,
  `page_id` int(11) NOT NULL,
  `offer_id` int(11) NOT NULL DEFAULT -1,
  `song_id` int(3) unsigned NOT NULL DEFAULT 0,
  `order_number` int(11) NOT NULL DEFAULT 99,
  `catalog_name` varchar(100) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL,
  `cost_credits` int(11) NOT NULL DEFAULT 5,
  `cost_points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(3) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 1,
  `limited_sells` int(11) NOT NULL DEFAULT 0,
  `limited_stack` int(11) NOT NULL DEFAULT 0,
  `extradata` varchar(500) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci DEFAULT '',
  `have_offer` enum('0','1') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '1',
  `club_only` enum('0','1') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '0',
  `rent_days` int(11) NOT NULL DEFAULT 0,
  `habbicon_id` int(11) NOT NULL DEFAULT 0,
  `dedup_rule` varchar(8) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `kept_id` int(11) DEFAULT NULL,
  `deleted_at` datetime NOT NULL DEFAULT current_timestamp(),
  KEY `dedup_id` (`id`),
  KEY `dedup_deleted_at` (`deleted_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_items_limited wordt geschreven
DROP TABLE IF EXISTS `catalog_items_limited`;
CREATE TABLE IF NOT EXISTS `catalog_items_limited` (
  `catalog_item_id` int(11) NOT NULL,
  `number` int(11) NOT NULL,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  `item_id` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `catalog_item_id` (`catalog_item_id`,`number`) USING BTREE,
  KEY `user_timestamp_index` (`user_id`,`timestamp`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_manager_history wordt geschreven
DROP TABLE IF EXISTS `catalog_manager_history`;
CREATE TABLE IF NOT EXISTS `catalog_manager_history` (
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
) ENGINE=InnoDB AUTO_INCREMENT=19 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_manager_state wordt geschreven
DROP TABLE IF EXISTS `catalog_manager_state`;
CREATE TABLE IF NOT EXISTS `catalog_manager_state` (
  `singleton_id` tinyint(4) NOT NULL,
  `revision` bigint(20) NOT NULL DEFAULT 0,
  `updated_at` timestamp(3) NOT NULL DEFAULT current_timestamp(3) ON UPDATE current_timestamp(3),
  PRIMARY KEY (`singleton_id`),
  CONSTRAINT `chk_catalog_manager_state_singleton` CHECK (`singleton_id` = 1),
  CONSTRAINT `chk_catalog_manager_state_revision` CHECK (`revision` >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_pages wordt geschreven
DROP TABLE IF EXISTS `catalog_pages`;
CREATE TABLE IF NOT EXISTS `catalog_pages` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `parent_id` int(11) NOT NULL DEFAULT -1,
  `page_layout` enum('default_3x3','club_buy','club_gift','frontpage','spaces','recycler','recycler_info','recycler_prizes','trophies','plasto','marketplace','marketplace_own_items','spaces_new','soundmachine','guilds','guild_furni','info_duckets','info_rentables','info_pets','roomads','single_bundle','sold_ltd_items','badge_display','bots','pets','pets2','pets3','productpage1','room_bundle','recent_purchases','default_3x3_color_grouping','guild_forum','vip_buy','info_loyalty','loyalty_vip_buy','collectibles','petcustomization','frontpage_featured','builders_club_frontpage','builders_club_addons','builders_club_loyalty','root','monkey','niko','mad_money','recolorable_furniture','page_heading') NOT NULL DEFAULT 'default_3x3',
  `caption_save` varchar(128) NOT NULL DEFAULT '',
  `caption` varchar(128) NOT NULL,
  `icon_color` int(5) NOT NULL DEFAULT 1,
  `icon_image` int(5) NOT NULL DEFAULT 1,
  `min_rank` int(5) NOT NULL DEFAULT 1,
  `order_num` int(5) NOT NULL DEFAULT 1,
  `room_id` int(5) NOT NULL DEFAULT 0,
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  `catalog_mode` enum('NORMAL','BUILDER','BOTH') NOT NULL DEFAULT 'NORMAL',
  `vip_only` enum('1','0') NOT NULL DEFAULT '0',
  `page_headline` varchar(1024) NOT NULL DEFAULT '',
  `page_teaser` varchar(64) NOT NULL DEFAULT '',
  `page_special` varchar(2048) NOT NULL DEFAULT '',
  `page_text1` text NOT NULL DEFAULT '',
  `page_text2` text NOT NULL DEFAULT '',
  `page_text_details` text NOT NULL DEFAULT '',
  `page_text_teaser` text NOT NULL DEFAULT '',
  `includes` varchar(32) NOT NULL DEFAULT '' COMMENT 'Example usage: 1;2;3\n This will include page 1, 2 and 3 in the current page.\n Note that permissions are only used for the current entry.',
  PRIMARY KEY (`id`),
  UNIQUE KEY `id_UNIQUE` (`id`),
  KEY `order_num` (`order_num`)
) ENGINE=InnoDB AUTO_INCREMENT=606 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_pages_bc wordt geschreven
DROP TABLE IF EXISTS `catalog_pages_bc`;
CREATE TABLE IF NOT EXISTS `catalog_pages_bc` (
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
) ENGINE=InnoDB AUTO_INCREMENT=177 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_pages_empty_backup wordt geschreven
DROP TABLE IF EXISTS `catalog_pages_empty_backup`;
CREATE TABLE IF NOT EXISTS `catalog_pages_empty_backup` (
  `backup_id` bigint(20) NOT NULL AUTO_INCREMENT,
  `id` int(11) NOT NULL,
  `parent_id` int(11) NOT NULL DEFAULT -1,
  `page_layout` enum('default_3x3','club_buy','club_gift','frontpage','spaces','recycler','recycler_info','recycler_prizes','trophies','plasto','marketplace','marketplace_own_items','spaces_new','soundmachine','guilds','guild_furni','info_duckets','info_rentables','info_pets','roomads','single_bundle','sold_ltd_items','badge_display','bots','pets','pets2','pets3','productpage1','room_bundle','recent_purchases','default_3x3_color_grouping','guild_forum','vip_buy','info_loyalty','loyalty_vip_buy','collectibles','petcustomization','frontpage_featured','builders_club_frontpage','builders_club_addons','builders_club_loyalty','root','monkey','niko','mad_money','recolorable_furniture') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT 'default_3x3',
  `caption_save` varchar(128) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `caption` varchar(128) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL,
  `icon_color` int(5) NOT NULL DEFAULT 1,
  `icon_image` int(5) NOT NULL DEFAULT 1,
  `min_rank` int(5) NOT NULL DEFAULT 1,
  `order_num` int(5) NOT NULL DEFAULT 1,
  `room_id` int(5) NOT NULL DEFAULT 0,
  `visible` enum('0','1') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '1',
  `enabled` enum('0','1') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '1',
  `club_only` enum('0','1') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '0',
  `catalog_mode` enum('NORMAL','BUILDER','BOTH') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT 'NORMAL',
  `vip_only` enum('1','0') CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '0',
  `page_headline` varchar(1024) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `page_teaser` varchar(64) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `page_special` varchar(2048) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `page_text1` text CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `page_text2` text CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `page_text_details` text CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `page_text_teaser` text CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '',
  `includes` varchar(32) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci NOT NULL DEFAULT '' COMMENT 'Example usage: 1;2;3\n This will include page 1, 2 and 3 in the current page.\n Note that permissions are only used for the current entry.',
  `deleted_at` datetime(6) NOT NULL,
  PRIMARY KEY (`backup_id`)
) ENGINE=InnoDB AUTO_INCREMENT=41 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.catalog_target_offers wordt geschreven
DROP TABLE IF EXISTS `catalog_target_offers`;
CREATE TABLE IF NOT EXISTS `catalog_target_offers` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `offer_code` varchar(32) NOT NULL,
  `title` varchar(128) NOT NULL DEFAULT '',
  `description` varchar(2048) NOT NULL DEFAULT '',
  `image` varchar(128) NOT NULL,
  `icon` varchar(128) NOT NULL,
  `end_timestamp` int(11) NOT NULL,
  `credits` int(5) NOT NULL DEFAULT 10,
  `points` int(5) NOT NULL DEFAULT 10,
  `points_type` int(3) NOT NULL DEFAULT 5,
  `purchase_limit` int(2) NOT NULL DEFAULT 5,
  `catalog_item` int(11) NOT NULL,
  `vars` varchar(1024) NOT NULL DEFAULT '' COMMENT 'List of strings seperated by a ;',
  PRIMARY KEY (`id`) USING BTREE,
  KEY `end_timestamp` (`end_timestamp`)
) ENGINE=InnoDB AUTO_INCREMENT=3 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.chatlogs_private wordt geschreven
DROP TABLE IF EXISTS `chatlogs_private`;
CREATE TABLE IF NOT EXISTS `chatlogs_private` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_from_id` int(11) NOT NULL,
  `user_to_id` int(11) NOT NULL,
  `message` varchar(255) NOT NULL,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `from_and_to` (`user_from_id`,`user_to_id`),
  KEY `idx_chatlogs_private_pair` (`user_from_id`,`user_to_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=19682 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.chatlogs_room wordt geschreven
DROP TABLE IF EXISTS `chatlogs_room`;
CREATE TABLE IF NOT EXISTS `chatlogs_room` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `user_from_id` int(11) NOT NULL,
  `user_to_id` int(11) NOT NULL DEFAULT 0,
  `message` varchar(255) NOT NULL,
  `timestamp` int(32) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `room_id` (`room_id`),
  KEY `user_from_id` (`user_from_id`)
) ENGINE=InnoDB AUTO_INCREMENT=22348 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.chat_bubbles wordt geschreven
DROP TABLE IF EXISTS `chat_bubbles`;
CREATE TABLE IF NOT EXISTS `chat_bubbles` (
  `type` int(11) NOT NULL AUTO_INCREMENT COMMENT 'Only 46 and higher will work',
  `name` varchar(255) NOT NULL DEFAULT '',
  `permission` varchar(255) NOT NULL DEFAULT '',
  `overridable` tinyint(1) NOT NULL DEFAULT 1,
  `triggers_talking_furniture` tinyint(1) NOT NULL DEFAULT 0,
  `catalog_item_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`type`)
) ENGINE=InnoDB AUTO_INCREMENT=10002 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.claimed_referral_logs wordt geschreven
DROP TABLE IF EXISTS `claimed_referral_logs`;
CREATE TABLE IF NOT EXISTS `claimed_referral_logs` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `ip_address` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `claimed_referral_logs_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.club_gift_claims wordt geschreven
DROP TABLE IF EXISTS `club_gift_claims`;
CREATE TABLE IF NOT EXISTS `club_gift_claims` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `catalog_item_id` int(11) NOT NULL,
  `catalog_name` varchar(100) NOT NULL DEFAULT '',
  `claimed_at` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_club_gift_claims_user` (`user_id`,`claimed_at`)
) ENGINE=InnoDB AUTO_INCREMENT=14 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_avatar_outfits wordt geschreven
DROP TABLE IF EXISTS `collectible_avatar_outfits`;
CREATE TABLE IF NOT EXISTS `collectible_avatar_outfits` (
  `product_code` varchar(64) NOT NULL,
  `figure` varchar(255) NOT NULL,
  `gender` char(1) NOT NULL DEFAULT 'M',
  `contract_key` varchar(32) NOT NULL DEFAULT 'habbo:avatar',
  PRIMARY KEY (`product_code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_claim_assets wordt geschreven
DROP TABLE IF EXISTS `collectible_claim_assets`;
CREATE TABLE IF NOT EXISTS `collectible_claim_assets` (
  `claim_key` varchar(96) NOT NULL,
  `asset_id` bigint(20) NOT NULL,
  `user_id` int(11) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`claim_key`,`asset_id`),
  KEY `idx_collectible_claim_assets_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_collections wordt geschreven
DROP TABLE IF EXISTS `collectible_collections`;
CREATE TABLE IF NOT EXISTS `collectible_collections` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_level_rewards wordt geschreven
DROP TABLE IF EXISTS `collectible_level_rewards`;
CREATE TABLE IF NOT EXISTS `collectible_level_rewards` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `min_level` int(11) NOT NULL DEFAULT 1,
  `product_code` varchar(64) NOT NULL,
  `claim_limit` int(11) NOT NULL DEFAULT 1,
  `valid_from` int(11) NOT NULL DEFAULT 0,
  `valid_to` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_mintables wordt geschreven
DROP TABLE IF EXISTS `collectible_mintables`;
CREATE TABLE IF NOT EXISTS `collectible_mintables` (
  `item_id` int(11) NOT NULL,
  `product_code` varchar(64) NOT NULL,
  `price` int(11) NOT NULL DEFAULT 1,
  `start_time` int(11) NOT NULL DEFAULT 0,
  `end_time` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_mint_token_offers wordt geschreven
DROP TABLE IF EXISTS `collectible_mint_token_offers`;
CREATE TABLE IF NOT EXISTS `collectible_mint_token_offers` (
  `offer_id` int(11) NOT NULL AUTO_INCREMENT,
  `product_code` varchar(64) NOT NULL DEFAULT '',
  `silver_price` int(11) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 1,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`offer_id`)
) ENGINE=InnoDB AUTO_INCREMENT=29318 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_products wordt geschreven
DROP TABLE IF EXISTS `collectible_products`;
CREATE TABLE IF NOT EXISTS `collectible_products` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.collectible_reward_boxes wordt geschreven
DROP TABLE IF EXISTS `collectible_reward_boxes`;
CREATE TABLE IF NOT EXISTS `collectible_reward_boxes` (
  `item_id` int(11) NOT NULL,
  `product_code` varchar(64) NOT NULL,
  `weight` int(11) NOT NULL DEFAULT 1,
  PRIMARY KEY (`item_id`,`product_code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.commandlogs wordt geschreven
DROP TABLE IF EXISTS `commandlogs`;
CREATE TABLE IF NOT EXISTS `commandlogs` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `command` varchar(256) NOT NULL DEFAULT '',
  `params` varchar(256) NOT NULL DEFAULT '',
  `succes` enum('no','yes') NOT NULL DEFAULT 'yes',
  PRIMARY KEY (`id`),
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=18590 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.community_goals wordt geschreven
DROP TABLE IF EXISTS `community_goals`;
CREATE TABLE IF NOT EXISTS `community_goals` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(64) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `active` tinyint(1) NOT NULL DEFAULT 0,
  `total_score` int(11) NOT NULL DEFAULT 0,
  `level_thresholds` varchar(255) NOT NULL DEFAULT '',
  `reward_user_limits` varchar(255) NOT NULL DEFAULT '',
  `vote_options` varchar(255) NOT NULL DEFAULT '',
  `expires_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `code` (`code`),
  KEY `active` (`active`,`enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.community_goal_contributions wordt geschreven
DROP TABLE IF EXISTS `community_goal_contributions`;
CREATE TABLE IF NOT EXISTS `community_goal_contributions` (
  `goal_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `score` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`goal_id`,`user_id`),
  KEY `score` (`goal_id`,`score`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.community_goal_prizes wordt geschreven
DROP TABLE IF EXISTS `community_goal_prizes`;
CREATE TABLE IF NOT EXISTS `community_goal_prizes` (
  `goal_id` int(11) NOT NULL,
  `prize_level` int(11) NOT NULL,
  `reward_code` varchar(100) NOT NULL DEFAULT '',
  `is_badge` tinyint(1) NOT NULL DEFAULT 0,
  `localized_name` varchar(100) NOT NULL DEFAULT '',
  `trophy_inscription` varchar(255) NOT NULL DEFAULT '',
  PRIMARY KEY (`goal_id`,`prize_level`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.community_goal_rewards_claimed wordt geschreven
DROP TABLE IF EXISTS `community_goal_rewards_claimed`;
CREATE TABLE IF NOT EXISTS `community_goal_rewards_claimed` (
  `goal_code` varchar(64) NOT NULL,
  `user_id` int(11) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`goal_code`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.community_goal_votes wordt geschreven
DROP TABLE IF EXISTS `community_goal_votes`;
CREATE TABLE IF NOT EXISTS `community_goal_votes` (
  `goal_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `option_id` int(11) NOT NULL,
  `voted_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`goal_id`,`user_id`),
  KEY `option_id` (`goal_id`,`option_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.crafting_altars_recipes wordt geschreven
DROP TABLE IF EXISTS `crafting_altars_recipes`;
CREATE TABLE IF NOT EXISTS `crafting_altars_recipes` (
  `altar_id` int(11) NOT NULL,
  `recipe_id` int(11) NOT NULL,
  UNIQUE KEY `altar_id` (`altar_id`,`recipe_id`) USING BTREE,
  KEY `fk_car_recipe` (`recipe_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.crafting_recipes wordt geschreven
DROP TABLE IF EXISTS `crafting_recipes`;
CREATE TABLE IF NOT EXISTS `crafting_recipes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `product_name` varchar(32) NOT NULL COMMENT 'WARNING! This field must match a entry in your productdata or crafting WILL NOT WORK!',
  `reward` int(11) NOT NULL,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  `achievement` varchar(255) NOT NULL DEFAULT '',
  `secret` enum('0','1') NOT NULL DEFAULT '1',
  `limited` enum('0','1') NOT NULL DEFAULT '0',
  `remaining` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `name` (`product_name`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=25 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.crafting_recipes_ingredients wordt geschreven
DROP TABLE IF EXISTS `crafting_recipes_ingredients`;
CREATE TABLE IF NOT EXISTS `crafting_recipes_ingredients` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `recipe_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `amount` int(11) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `fk_cri_recipe` (`recipe_id`)
) ENGINE=InnoDB AUTO_INCREMENT=55 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.custom_nick_icons_catalog wordt geschreven
DROP TABLE IF EXISTS `custom_nick_icons_catalog`;
CREATE TABLE IF NOT EXISTS `custom_nick_icons_catalog` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `icon_key` varchar(50) NOT NULL,
  `display_name` varchar(100) NOT NULL DEFAULT '',
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_icon_key` (`icon_key`)
) ENGINE=InnoDB AUTO_INCREMENT=56 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.custom_prefixes_catalog wordt geschreven
DROP TABLE IF EXISTS `custom_prefixes_catalog`;
CREATE TABLE IF NOT EXISTS `custom_prefixes_catalog` (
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
) ENGINE=InnoDB AUTO_INCREMENT=4 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.custom_prefix_blacklist wordt geschreven
DROP TABLE IF EXISTS `custom_prefix_blacklist`;
CREATE TABLE IF NOT EXISTS `custom_prefix_blacklist` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `word` varchar(100) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_word` (`word`)
) ENGINE=InnoDB AUTO_INCREMENT=5 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.custom_prefix_settings wordt geschreven
DROP TABLE IF EXISTS `custom_prefix_settings`;
CREATE TABLE IF NOT EXISTS `custom_prefix_settings` (
  `key_name` varchar(100) NOT NULL,
  `value` varchar(255) NOT NULL,
  PRIMARY KEY (`key_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.daily_tasks wordt geschreven
DROP TABLE IF EXISTS `daily_tasks`;
CREATE TABLE IF NOT EXISTS `daily_tasks` (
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
) ENGINE=InnoDB AUTO_INCREMENT=14 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.emulator_api wordt geschreven
DROP TABLE IF EXISTS `emulator_api`;
CREATE TABLE IF NOT EXISTS `emulator_api` (
  `key` varchar(191) NOT NULL,
  `value` text DEFAULT NULL,
  `comment` text DEFAULT NULL,
  PRIMARY KEY (`key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.emulator_errors wordt geschreven
DROP TABLE IF EXISTS `emulator_errors`;
CREATE TABLE IF NOT EXISTS `emulator_errors` (
  `id` int(16) NOT NULL AUTO_INCREMENT,
  `timestamp` int(32) NOT NULL DEFAULT 0,
  `version` varchar(64) NOT NULL,
  `build_hash` varchar(64) NOT NULL,
  `type` varchar(32) NOT NULL DEFAULT 'Exception',
  `stacktrace` longblob NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.emulator_settings wordt geschreven
DROP TABLE IF EXISTS `emulator_settings`;
CREATE TABLE IF NOT EXISTS `emulator_settings` (
  `key` varchar(100) NOT NULL,
  `value` varchar(512) NOT NULL,
  `comment` text DEFAULT '',
  PRIMARY KEY (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.emulator_settings_backup_sweep wordt geschreven
DROP TABLE IF EXISTS `emulator_settings_backup_sweep`;
CREATE TABLE IF NOT EXISTS `emulator_settings_backup_sweep` (
  `key` varchar(100) NOT NULL,
  `value` varchar(512) NOT NULL,
  `comment` text DEFAULT '',
  PRIMARY KEY (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.emulator_texts wordt geschreven
DROP TABLE IF EXISTS `emulator_texts`;
CREATE TABLE IF NOT EXISTS `emulator_texts` (
  `key` varchar(100) NOT NULL,
  `value` varchar(4096) NOT NULL,
  PRIMARY KEY (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.flyway_schema_history wordt geschreven
DROP TABLE IF EXISTS `flyway_schema_history`;
CREATE TABLE IF NOT EXISTS `flyway_schema_history` (
  `installed_rank` int(11) NOT NULL,
  `version` varchar(50) DEFAULT NULL,
  `description` varchar(200) NOT NULL,
  `type` varchar(20) NOT NULL,
  `script` varchar(1000) NOT NULL,
  `checksum` int(11) DEFAULT NULL,
  `installed_by` varchar(100) NOT NULL,
  `installed_on` timestamp NOT NULL DEFAULT current_timestamp(),
  `execution_time` int(11) NOT NULL,
  `success` tinyint(1) NOT NULL,
  PRIMARY KEY (`installed_rank`),
  KEY `flyway_schema_history_s_idx` (`success`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.furnidata_edit_log wordt geschreven
DROP TABLE IF EXISTS `furnidata_edit_log`;
CREATE TABLE IF NOT EXISTS `furnidata_edit_log` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.gift_wrappers wordt geschreven
DROP TABLE IF EXISTS `gift_wrappers`;
CREATE TABLE IF NOT EXISTS `gift_wrappers` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `sprite_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `type` enum('gift','wrapper') NOT NULL DEFAULT 'wrapper',
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=18 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci PAGE_CHECKSUM=0 TRANSACTIONAL=0;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.group_invitations wordt geschreven
DROP TABLE IF EXISTS `group_invitations`;
CREATE TABLE IF NOT EXISTS `group_invitations` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guide_tours wordt geschreven
DROP TABLE IF EXISTS `guide_tours`;
CREATE TABLE IF NOT EXISTS `guide_tours` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guilds wordt geschreven
DROP TABLE IF EXISTS `guilds`;
CREATE TABLE IF NOT EXISTS `guilds` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `name` varchar(50) NOT NULL DEFAULT '',
  `description` varchar(250) NOT NULL DEFAULT '',
  `room_id` int(11) NOT NULL DEFAULT 0,
  `state` int(3) NOT NULL DEFAULT 0,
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
  KEY `idx_guilds_user_id` (`user_id`),
  KEY `idx_guilds_room_id` (`room_id`),
  CONSTRAINT `fk_guilds_user` FOREIGN KEY (`user_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB AUTO_INCREMENT=379 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guilds_elements wordt geschreven
DROP TABLE IF EXISTS `guilds_elements`;
CREATE TABLE IF NOT EXISTS `guilds_elements` (
  `id` int(11) NOT NULL,
  `firstvalue` varchar(300) NOT NULL,
  `secondvalue` varchar(300) NOT NULL,
  `type` varchar(50) NOT NULL,
  `enabled` enum('0','1') NOT NULL DEFAULT '1',
  UNIQUE KEY `id` (`id`,`type`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guilds_forums_comments wordt geschreven
DROP TABLE IF EXISTS `guilds_forums_comments`;
CREATE TABLE IF NOT EXISTS `guilds_forums_comments` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `thread_id` int(10) unsigned NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `message` text NOT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `state` int(11) NOT NULL DEFAULT 0,
  `admin_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `thread_data` (`thread_id`,`user_id`,`created_at`,`state`) USING BTREE,
  KEY `idx_gfc_user_id` (`user_id`)
) ENGINE=InnoDB AUTO_INCREMENT=128 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=COMPACT;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guilds_forums_threads wordt geschreven
DROP TABLE IF EXISTS `guilds_forums_threads`;
CREATE TABLE IF NOT EXISTS `guilds_forums_threads` (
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
  KEY `idx_gft_guild_id` (`guild_id`),
  KEY `idx_gft_opener_id` (`opener_id`),
  KEY `idx_guild_forum_threads_guild_id` (`guild_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=64 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=COMPACT;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guilds_members wordt geschreven
DROP TABLE IF EXISTS `guilds_members`;
CREATE TABLE IF NOT EXISTS `guilds_members` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `guild_id` int(11) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `level_id` int(3) NOT NULL DEFAULT 0,
  `member_since` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `guild_id` (`guild_id`) USING BTREE,
  KEY `userdata` (`user_id`,`guild_id`) USING BTREE,
  KEY `level_id` (`level_id`) USING BTREE,
  KEY `member_since` (`member_since`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=2877 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.guild_forum_views wordt geschreven
DROP TABLE IF EXISTS `guild_forum_views`;
CREATE TABLE IF NOT EXISTS `guild_forum_views` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `guild_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `user_guild` (`user_id`,`guild_id`),
  KEY `idx_gfv_user_id` (`user_id`),
  KEY `idx_gfv_guild_id` (`guild_id`)
) ENGINE=InnoDB AUTO_INCREMENT=248 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.habbicons wordt geschreven
DROP TABLE IF EXISTS `habbicons`;
CREATE TABLE IF NOT EXISTS `habbicons` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.habbicon_collections wordt geschreven
DROP TABLE IF EXISTS `habbicon_collections`;
CREATE TABLE IF NOT EXISTS `habbicon_collections` (
  `id` int(11) NOT NULL,
  `name` varchar(100) NOT NULL,
  `reward_id` int(11) NOT NULL DEFAULT 0,
  `cost_credits` int(10) unsigned NOT NULL DEFAULT 0,
  `cost_points` int(10) unsigned NOT NULL DEFAULT 0,
  `points_type` int(10) unsigned NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.habbo_mentions wordt geschreven
DROP TABLE IF EXISTS `habbo_mentions`;
CREATE TABLE IF NOT EXISTS `habbo_mentions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `target_user_id` int(11) NOT NULL,
  `sender_user_id` int(11) NOT NULL,
  `sender_username` varchar(64) NOT NULL DEFAULT '',
  `room_id` int(11) NOT NULL,
  `room_name` varchar(255) NOT NULL DEFAULT '',
  `message` varchar(255) NOT NULL DEFAULT '',
  `mention_type` tinyint(4) NOT NULL DEFAULT 0,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  `read` tinyint(4) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_target_read` (`target_user_id`,`read`)
) ENGINE=InnoDB AUTO_INCREMENT=21 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.home_categories wordt geschreven
DROP TABLE IF EXISTS `home_categories`;
CREATE TABLE IF NOT EXISTS `home_categories` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `order` int(11) NOT NULL DEFAULT 0,
  `name` varchar(255) NOT NULL,
  `icon` varchar(255) DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=21 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.home_items wordt geschreven
DROP TABLE IF EXISTS `home_items`;
CREATE TABLE IF NOT EXISTS `home_items` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `home_category_id` bigint(20) unsigned DEFAULT NULL,
  `type` char(1) NOT NULL,
  `order` int(11) NOT NULL DEFAULT 0,
  `name` varchar(255) NOT NULL,
  `image` varchar(255) NOT NULL,
  `price` int(11) NOT NULL,
  `currency_type` int(11) NOT NULL DEFAULT -1,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `limit` int(11) DEFAULT NULL,
  `total_bought` int(11) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `home_items_category` (`home_category_id`),
  KEY `home_items_type` (`type`)
) ENGINE=InnoDB AUTO_INCREMENT=591 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.hotelview_landing_settings wordt geschreven
DROP TABLE IF EXISTS `hotelview_landing_settings`;
CREATE TABLE IF NOT EXISTS `hotelview_landing_settings` (
  `id` tinyint(3) unsigned NOT NULL,
  `background_url` varchar(512) NOT NULL DEFAULT '',
  `left_url` varchar(512) NOT NULL DEFAULT '',
  `right_url` varchar(512) NOT NULL DEFAULT '',
  `drape_url` varchar(512) NOT NULL DEFAULT '',
  `left_x` int(11) NOT NULL DEFAULT -1,
  `left_y` int(11) NOT NULL DEFAULT -1,
  `right_x` int(11) NOT NULL DEFAULT -1,
  `right_y` int(11) NOT NULL DEFAULT -1,
  `drape_x` int(11) NOT NULL DEFAULT -1,
  `drape_y` int(11) NOT NULL DEFAULT -1,
  `hall_of_fame_x` int(11) NOT NULL DEFAULT -1,
  `hall_of_fame_y` int(11) NOT NULL DEFAULT -1,
  `hall_of_fame_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `hall_of_fame_mode` varchar(32) NOT NULL DEFAULT 'latest_registered',
  `hall_of_fame_currency_type` int(11) NOT NULL DEFAULT 0,
  `background_under_toolbar` tinyint(1) NOT NULL DEFAULT 1,
  `christmas_enabled` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.hotelview_landing_slots wordt geschreven
DROP TABLE IF EXISTS `hotelview_landing_slots`;
CREATE TABLE IF NOT EXISTS `hotelview_landing_slots` (
  `id` tinyint(3) unsigned NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `type` varchar(48) NOT NULL DEFAULT 'promotion',
  `title` varchar(100) NOT NULL DEFAULT '',
  `body` varchar(500) NOT NULL DEFAULT '',
  `image_url` varchar(512) NOT NULL DEFAULT '',
  `button_text` varchar(100) NOT NULL DEFAULT '',
  `link` varchar(512) NOT NULL DEFAULT '',
  `progress` tinyint(3) unsigned NOT NULL DEFAULT 0,
  `progress_label` varchar(100) NOT NULL DEFAULT '',
  `config_json` text NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.hotelview_landing_votes wordt geschreven
DROP TABLE IF EXISTS `hotelview_landing_votes`;
CREATE TABLE IF NOT EXISTS `hotelview_landing_votes` (
  `slot_id` tinyint(3) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `option_id` tinyint(3) unsigned NOT NULL,
  PRIMARY KEY (`slot_id`,`user_id`),
  KEY `hotelview_landing_votes_option` (`slot_id`,`option_id`),
  KEY `idx_hotelview_landing_votes_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.hotelview_news wordt geschreven
DROP TABLE IF EXISTS `hotelview_news`;
CREATE TABLE IF NOT EXISTS `hotelview_news` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `title` varchar(100) NOT NULL,
  `text` varchar(500) NOT NULL,
  `button_text` varchar(50) NOT NULL,
  `button_type` enum('client','web') NOT NULL DEFAULT 'web',
  `button_link` varchar(200) NOT NULL,
  `image` varchar(200) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=4 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.hot_looks wordt geschreven
DROP TABLE IF EXISTS `hot_looks`;
CREATE TABLE IF NOT EXISTS `hot_looks` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `gender` char(1) NOT NULL DEFAULT 'M',
  `figure` varchar(255) NOT NULL,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `gender_enabled` (`gender`,`enabled`,`sort_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.housekeeping_log wordt geschreven
DROP TABLE IF EXISTS `housekeeping_log`;
CREATE TABLE IF NOT EXISTS `housekeeping_log` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.housekeeping_user_notes wordt geschreven
DROP TABLE IF EXISTS `housekeeping_user_notes`;
CREATE TABLE IF NOT EXISTS `housekeeping_user_notes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `author_id` int(11) NOT NULL,
  `author_name` varchar(64) NOT NULL DEFAULT '',
  `note` varchar(500) NOT NULL DEFAULT '',
  `created_at` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.infostand_backgrounds wordt geschreven
DROP TABLE IF EXISTS `infostand_backgrounds`;
CREATE TABLE IF NOT EXISTS `infostand_backgrounds` (
  `id` int(11) NOT NULL,
  `category` enum('background','stand','overlay','card','border','banner','accent') NOT NULL,
  `min_rank` int(11) NOT NULL DEFAULT 0,
  `is_hc_only` tinyint(1) NOT NULL DEFAULT 0,
  `is_ambassador_only` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`,`category`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items wordt geschreven
DROP TABLE IF EXISTS `items`;
CREATE TABLE IF NOT EXISTS `items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `item_id` int(11) unsigned DEFAULT 0,
  `wall_pos` varchar(20) NOT NULL DEFAULT '',
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` double(10,6) NOT NULL DEFAULT 0.000000,
  `rot` int(11) NOT NULL DEFAULT 0,
  `extra_data` varchar(2096) NOT NULL DEFAULT '',
  `wired_data` varchar(4096) DEFAULT NULL,
  `limited_data` varchar(10) NOT NULL DEFAULT '0:0',
  `guild_id` int(32) NOT NULL DEFAULT 0,
  `expires` int(11) NOT NULL DEFAULT -1,
  `allow_underpass` tinyint(4) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `itemsdata` (`room_id`,`item_id`) USING BTREE,
  KEY `room_id` (`room_id`)
) ENGINE=InnoDB AUTO_INCREMENT=1675097 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items_base wordt geschreven
DROP TABLE IF EXISTS `items_base`;
CREATE TABLE IF NOT EXISTS `items_base` (
  `id` int(11) unsigned NOT NULL AUTO_INCREMENT,
  `sprite_id` int(11) NOT NULL DEFAULT 0,
  `item_name` varchar(70) NOT NULL,
  `public_name` varchar(56) NOT NULL DEFAULT '0',
  `width` int(11) NOT NULL DEFAULT 1,
  `length` int(11) NOT NULL DEFAULT 1,
  `stack_height` double(4,2) NOT NULL DEFAULT 0.00,
  `allow_stack` enum('0','1') NOT NULL DEFAULT '0',
  `allow_sit` enum('0','1') NOT NULL DEFAULT '0',
  `allow_lay` enum('0','1') NOT NULL DEFAULT '0',
  `allow_walk` enum('0','1') NOT NULL DEFAULT '0',
  `allow_gift` enum('0','1') NOT NULL DEFAULT '1',
  `allow_trade` enum('0','1') NOT NULL DEFAULT '1',
  `allow_recycle` enum('0','1') NOT NULL DEFAULT '0',
  `allow_marketplace_sell` enum('0','1') NOT NULL DEFAULT '1',
  `allow_inventory_stack` enum('0','1') NOT NULL DEFAULT '1',
  `type` enum('s','i','e','h','v','r','b','p') NOT NULL DEFAULT 's',
  `interaction_type` varchar(500) NOT NULL DEFAULT 'default',
  `interaction_modes_count` int(11) NOT NULL DEFAULT 1,
  `vending_ids` varchar(255) NOT NULL DEFAULT '0',
  `multiheight` varchar(50) NOT NULL DEFAULT '0',
  `customparams` varchar(256) NOT NULL DEFAULT '0',
  `effect_id_male` int(3) NOT NULL DEFAULT 0,
  `effect_id_female` int(3) NOT NULL DEFAULT 0,
  `clothing_on_walk` varchar(255) NOT NULL DEFAULT '0',
  PRIMARY KEY (`id`),
  KEY `sprite_id` (`sprite_id`),
  KEY `type` (`type`),
  FULLTEXT KEY `item_name` (`item_name`)
) ENGINE=InnoDB AUTO_INCREMENT=1100012507 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items_crackable wordt geschreven
DROP TABLE IF EXISTS `items_crackable`;
CREATE TABLE IF NOT EXISTS `items_crackable` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_id` int(11) unsigned NOT NULL,
  `item_name` varchar(255) NOT NULL DEFAULT '' COMMENT 'Item name for identification',
  `count` int(11) NOT NULL,
  `prizes` varchar(1500) NOT NULL COMMENT 'Used in the format of item_id:chance;item_id_2:chance. item_id must be id in the items_base table. Default value for chance is 100.',
  `achievement_tick` varchar(64) NOT NULL,
  `achievement_cracked` varchar(64) NOT NULL,
  `required_effect` int(3) NOT NULL DEFAULT 0,
  `subscription_duration` int(3) DEFAULT NULL,
  `subscription_type` varchar(255) DEFAULT NULL COMMENT 'hc for Habbo Club, bc for Builders Club',
  PRIMARY KEY (`id`),
  KEY `idx_items_crackable_item_id` (`item_id`)
) ENGINE=InnoDB AUTO_INCREMENT=298 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items_highscore_data wordt geschreven
DROP TABLE IF EXISTS `items_highscore_data`;
CREATE TABLE IF NOT EXISTS `items_highscore_data` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_id` int(11) NOT NULL,
  `user_ids` varchar(500) NOT NULL,
  `score` int(11) NOT NULL,
  `is_win` tinyint(1) DEFAULT 0,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=359 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items_hoppers wordt geschreven
DROP TABLE IF EXISTS `items_hoppers`;
CREATE TABLE IF NOT EXISTS `items_hoppers` (
  `item_id` int(11) NOT NULL,
  `base_item` int(11) NOT NULL,
  PRIMARY KEY (`item_id`),
  KEY `item_id` (`item_id`),
  KEY `base_item` (`base_item`),
  KEY `idx_items_hoppers_base_item` (`base_item`,`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items_presents wordt geschreven
DROP TABLE IF EXISTS `items_presents`;
CREATE TABLE IF NOT EXISTS `items_presents` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_id` int(11) NOT NULL,
  `base_item_reward` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `item_id` (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.items_teleports wordt geschreven
DROP TABLE IF EXISTS `items_teleports`;
CREATE TABLE IF NOT EXISTS `items_teleports` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `teleport_one_id` int(11) NOT NULL,
  `teleport_two_id` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `teleport_one_id` (`teleport_one_id`,`teleport_two_id`)
) ENGINE=InnoDB AUTO_INCREMENT=3069 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.item_plants wordt geschreven
DROP TABLE IF EXISTS `item_plants`;
CREATE TABLE IF NOT EXISTS `item_plants` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_name` varchar(70) NOT NULL,
  `grow_counts` int(11) NOT NULL DEFAULT 1,
  `death_count` int(11) NOT NULL DEFAULT 2,
  PRIMARY KEY (`id`),
  UNIQUE KEY `item_name` (`item_name`)
) ENGINE=InnoDB AUTO_INCREMENT=27 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.item_plants_data wordt geschreven
DROP TABLE IF EXISTS `item_plants_data`;
CREATE TABLE IF NOT EXISTS `item_plants_data` (
  `item_id` int(11) NOT NULL,
  `count_state` int(11) NOT NULL DEFAULT 0,
  `last_water_date` int(11) NOT NULL DEFAULT 0,
  `state` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.livecam_rooms wordt geschreven
DROP TABLE IF EXISTS `livecam_rooms`;
CREATE TABLE IF NOT EXISTS `livecam_rooms` (
  `room_id` int(11) NOT NULL,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`room_id`),
  KEY `livecam_rooms_order` (`enabled`,`sort_order`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.logs_economy wordt geschreven
DROP TABLE IF EXISTS `logs_economy`;
CREATE TABLE IF NOT EXISTS `logs_economy` (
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
) ENGINE=InnoDB AUTO_INCREMENT=123681 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.logs_hc_payday wordt geschreven
DROP TABLE IF EXISTS `logs_hc_payday`;
CREATE TABLE IF NOT EXISTS `logs_hc_payday` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `timestamp` int(10) unsigned DEFAULT NULL,
  `user_id` int(11) DEFAULT NULL,
  `hc_streak` int(10) unsigned DEFAULT NULL,
  `total_coins_spent` int(10) unsigned DEFAULT NULL,
  `reward_coins_spent` int(10) unsigned DEFAULT NULL,
  `reward_streak` int(10) unsigned DEFAULT NULL,
  `total_payout` int(10) unsigned DEFAULT NULL,
  `currency` varchar(255) DEFAULT NULL,
  `claimed` tinyint(1) DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `timestamp` (`timestamp`),
  KEY `user_id` (`user_id`),
  KEY `idx_lhcp_user_claimed` (`user_id`,`claimed`)
) ENGINE=InnoDB AUTO_INCREMENT=178787 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.logs_shop_purchases wordt geschreven
DROP TABLE IF EXISTS `logs_shop_purchases`;
CREATE TABLE IF NOT EXISTS `logs_shop_purchases` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `timestamp` int(10) unsigned DEFAULT NULL,
  `user_id` int(11) DEFAULT NULL,
  `catalog_item_id` int(10) unsigned DEFAULT NULL,
  `item_ids` longtext DEFAULT NULL,
  `catalog_name` varchar(255) DEFAULT NULL,
  `cost_credits` int(10) DEFAULT NULL,
  `cost_points` int(10) DEFAULT NULL,
  `points_type` int(10) DEFAULT NULL,
  `amount` int(10) DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `timestamp` (`timestamp`),
  KEY `user_id` (`user_id`)
) ENGINE=InnoDB AUTO_INCREMENT=24702 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.logs_soundboard wordt geschreven
DROP TABLE IF EXISTS `logs_soundboard`;
CREATE TABLE IF NOT EXISTS `logs_soundboard` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.marketplace_items wordt geschreven
DROP TABLE IF EXISTS `marketplace_items`;
CREATE TABLE IF NOT EXISTS `marketplace_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `item_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `price` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `sold_timestamp` int(11) NOT NULL DEFAULT 0,
  `state` int(1) NOT NULL DEFAULT 1,
  `seller_claimed` tinyint(1) NOT NULL DEFAULT 0,
  `nft` tinyint(1) NOT NULL DEFAULT 0,
  `recipient_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`),
  KEY `item_id` (`item_id`),
  KEY `idx_marketplace_items_user_id` (`user_id`,`id`),
  KEY `idx_marketplace_items_state_timestamp_price` (`state`,`timestamp`,`price`),
  KEY `idx_marketplace_items_state_sold_timestamp` (`state`,`sold_timestamp`),
  KEY `idx_marketplace_items_recipient` (`recipient_id`,`state`)
) ENGINE=InnoDB AUTO_INCREMENT=4454 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_categories wordt geschreven
DROP TABLE IF EXISTS `messenger_categories`;
CREATE TABLE IF NOT EXISTS `messenger_categories` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(25) NOT NULL,
  `user_id` int(11) NOT NULL,
  UNIQUE KEY `identifier` (`id`),
  KEY `user_id` (`user_id`),
  KEY `idx_messenger_categories_user_id` (`user_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_conversations wordt geschreven
DROP TABLE IF EXISTS `messenger_conversations`;
CREATE TABLE IF NOT EXISTS `messenger_conversations` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `type` enum('direct','group') NOT NULL,
  `direct_key` varchar(64) DEFAULT NULL,
  `name` varchar(100) DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  `updated_at` timestamp NOT NULL DEFAULT current_timestamp() ON UPDATE current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_messenger_direct_key` (`direct_key`),
  KEY `idx_messenger_updated` (`updated_at`)
) ENGINE=InnoDB AUTO_INCREMENT=1112 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_friendrequests wordt geschreven
DROP TABLE IF EXISTS `messenger_friendrequests`;
CREATE TABLE IF NOT EXISTS `messenger_friendrequests` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_to_id` int(11) NOT NULL DEFAULT 0,
  `user_from_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `uq_messenger_friendrequests_pair` (`user_to_id`,`user_from_id`),
  KEY `idx_fr_user_to_id` (`user_to_id`),
  KEY `idx_fr_user_from_id` (`user_from_id`)
) ENGINE=InnoDB AUTO_INCREMENT=16391 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_friendships wordt geschreven
DROP TABLE IF EXISTS `messenger_friendships`;
CREATE TABLE IF NOT EXISTS `messenger_friendships` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_one_id` int(11) NOT NULL DEFAULT 0,
  `user_two_id` int(11) NOT NULL DEFAULT 0,
  `relation` int(1) NOT NULL DEFAULT 0,
  `friends_since` int(11) NOT NULL DEFAULT 0,
  `category` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `uq_messenger_friendships_pair` (`user_one_id`,`user_two_id`),
  KEY `user_two_id` (`user_two_id`),
  KEY `idx_messenger_friendships_user_category` (`user_one_id`,`category`,`user_two_id`)
) ENGINE=InnoDB AUTO_INCREMENT=24395 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_members wordt geschreven
DROP TABLE IF EXISTS `messenger_members`;
CREATE TABLE IF NOT EXISTS `messenger_members` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_messages wordt geschreven
DROP TABLE IF EXISTS `messenger_messages`;
CREATE TABLE IF NOT EXISTS `messenger_messages` (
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
) ENGINE=InnoDB AUTO_INCREMENT=345 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.messenger_offline wordt geschreven
DROP TABLE IF EXISTS `messenger_offline`;
CREATE TABLE IF NOT EXISTS `messenger_offline` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `user_from_id` int(11) NOT NULL DEFAULT 0,
  `message` varchar(500) NOT NULL,
  `sended_on` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_messenger_offline_user_id` (`user_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=6 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.mystery_box_prizes wordt geschreven
DROP TABLE IF EXISTS `mystery_box_prizes`;
CREATE TABLE IF NOT EXISTS `mystery_box_prizes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `catalog_item_id` int(11) NOT NULL,
  `colour` varchar(32) NOT NULL DEFAULT '',
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `weight` int(11) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `colour_enabled` (`colour`,`enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.namechange_log wordt geschreven
DROP TABLE IF EXISTS `namechange_log`;
CREATE TABLE IF NOT EXISTS `namechange_log` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `old_name` varchar(32) NOT NULL,
  `new_name` varchar(32) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_namechange_user_id` (`user_id`),
  KEY `idx_namechange_log_user_time` (`user_id`,`timestamp`)
) ENGINE=InnoDB AUTO_INCREMENT=404 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.navigator_filter wordt geschreven
DROP TABLE IF EXISTS `navigator_filter`;
CREATE TABLE IF NOT EXISTS `navigator_filter` (
  `key` varchar(11) NOT NULL,
  `field` varchar(32) NOT NULL,
  `compare` enum('equals','equals_ignore_case','contains') NOT NULL,
  `database_query` varchar(1024) NOT NULL,
  PRIMARY KEY (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.navigator_flatcats wordt geschreven
DROP TABLE IF EXISTS `navigator_flatcats`;
CREATE TABLE IF NOT EXISTS `navigator_flatcats` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `min_rank` int(11) NOT NULL DEFAULT 0,
  `caption_save` varchar(32) NOT NULL DEFAULT 'caption_save',
  `caption` varchar(100) NOT NULL,
  `can_trade` enum('0','1') NOT NULL DEFAULT '1',
  `max_user_count` int(11) NOT NULL DEFAULT 100,
  `public` enum('0','1') NOT NULL DEFAULT '0',
  `list_type` int(11) NOT NULL DEFAULT 0 COMMENT 'Display mode in the navigator. 0 for list, 1 for thumbnails.',
  `order_num` int(3) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=13 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.navigator_lifted_rooms wordt geschreven
DROP TABLE IF EXISTS `navigator_lifted_rooms`;
CREATE TABLE IF NOT EXISTS `navigator_lifted_rooms` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.navigator_publiccats wordt geschreven
DROP TABLE IF EXISTS `navigator_publiccats`;
CREATE TABLE IF NOT EXISTS `navigator_publiccats` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(32) NOT NULL DEFAULT 'Staff Picks',
  `image` enum('0','1') NOT NULL DEFAULT '0',
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  `order_num` int(3) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `visible` (`visible`)
) ENGINE=InnoDB AUTO_INCREMENT=7 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.navigator_publics wordt geschreven
DROP TABLE IF EXISTS `navigator_publics`;
CREATE TABLE IF NOT EXISTS `navigator_publics` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `public_cat_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  `visible` enum('0','1') NOT NULL DEFAULT '1',
  PRIMARY KEY (`id`),
  KEY `fk_navpub_cat` (`public_cat_id`),
  KEY `fk_navpub_room` (`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.nux_gifts wordt geschreven
DROP TABLE IF EXISTS `nux_gifts`;
CREATE TABLE IF NOT EXISTS `nux_gifts` (
  `id` int(3) NOT NULL AUTO_INCREMENT,
  `type` enum('item','room') NOT NULL DEFAULT 'item',
  `value` varchar(32) NOT NULL COMMENT 'If type item then items.item_name. If type room then room id to copy.',
  `image` varchar(256) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=4 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_article_categories wordt geschreven
DROP TABLE IF EXISTS `octane_cms_article_categories`;
CREATE TABLE IF NOT EXISTS `octane_cms_article_categories` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(50) NOT NULL,
  `slug` varchar(60) NOT NULL,
  `color` char(7) NOT NULL DEFAULT '#327fa8',
  `position` int(11) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `description` varchar(255) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `slug` (`slug`)
) ENGINE=InnoDB AUTO_INCREMENT=8 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_audit wordt geschreven
DROP TABLE IF EXISTS `octane_cms_audit`;
CREATE TABLE IF NOT EXISTS `octane_cms_audit` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `username` varchar(50) NOT NULL,
  `action` varchar(100) NOT NULL,
  `target` varchar(255) DEFAULT NULL,
  `details` text DEFAULT NULL,
  `ip_address` varchar(45) DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  KEY `octane_cms_audit_created` (`created_at`),
  KEY `octane_cms_audit_user` (`user_id`)
) ENGINE=InnoDB AUTO_INCREMENT=9 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_claims wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_claims`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_claims` (
  `reward_id` int(10) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `season_id` int(10) unsigned NOT NULL,
  `status` varchar(12) NOT NULL DEFAULT 'delivering',
  `claimed_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`reward_id`,`user_id`),
  KEY `octane_cms_bp_claims_user` (`season_id`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_missions wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_missions`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_missions` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `season_id` int(10) unsigned DEFAULT NULL,
  `title` varchar(80) NOT NULL,
  `description` varchar(255) DEFAULT NULL,
  `period` varchar(10) NOT NULL DEFAULT 'daily',
  `metric` varchar(30) NOT NULL,
  `target` int(10) unsigned NOT NULL DEFAULT 1,
  `xp` int(10) unsigned NOT NULL DEFAULT 50,
  `gold_only` tinyint(1) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  `position` int(11) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_mission_runs wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_mission_runs`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_mission_runs` (
  `mission_id` int(10) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `period_key` varchar(12) NOT NULL,
  `baseline` bigint(20) NOT NULL DEFAULT 0,
  `claimed_at` datetime DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`mission_id`,`user_id`,`period_key`),
  KEY `octane_cms_bp_runs_user` (`user_id`,`period_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_players wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_players`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_players` (
  `season_id` int(10) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `xp` int(10) unsigned NOT NULL DEFAULT 0,
  `gold` tinyint(1) NOT NULL DEFAULT 0,
  `gold_at` datetime DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`season_id`,`user_id`),
  KEY `octane_cms_bp_players_xp` (`season_id`,`xp`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_prizes wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_prizes`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_prizes` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `season_id` int(10) unsigned NOT NULL,
  `rank_from` int(10) unsigned NOT NULL DEFAULT 1,
  `rank_to` int(10) unsigned NOT NULL DEFAULT 1,
  `type` varchar(20) NOT NULL,
  `value` varchar(100) DEFAULT NULL,
  `amount` int(10) unsigned NOT NULL DEFAULT 1,
  `label` varchar(80) DEFAULT NULL,
  `image` varchar(255) DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `octane_cms_bp_prizes_season` (`season_id`,`rank_from`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_prize_awards wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_prize_awards`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_prize_awards` (
  `prize_id` int(10) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `season_id` int(10) unsigned NOT NULL,
  `rank` int(10) unsigned NOT NULL,
  `status` varchar(12) NOT NULL DEFAULT 'pending',
  `attempts` int(10) unsigned NOT NULL DEFAULT 0,
  `delivered_at` datetime DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`prize_id`,`user_id`),
  KEY `octane_cms_bp_awards_status` (`status`,`season_id`),
  KEY `octane_cms_bp_awards_user` (`user_id`,`season_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_rewards wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_rewards`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_rewards` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `season_id` int(10) unsigned NOT NULL,
  `tier` int(10) unsigned NOT NULL,
  `track` varchar(10) NOT NULL DEFAULT 'free',
  `type` varchar(20) NOT NULL,
  `value` varchar(100) DEFAULT NULL,
  `amount` int(10) unsigned NOT NULL DEFAULT 1,
  `label` varchar(80) DEFAULT NULL,
  `image` varchar(255) DEFAULT NULL,
  `featured` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `octane_cms_bp_rewards_season` (`season_id`,`tier`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_seasons wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_seasons`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_seasons` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(80) NOT NULL,
  `description` varchar(500) DEFAULT NULL,
  `starts_at` datetime NOT NULL,
  `ends_at` datetime NOT NULL,
  `tier_xp` int(10) unsigned NOT NULL DEFAULT 100,
  `tier_growth` int(10) unsigned NOT NULL DEFAULT 10,
  `max_tier` int(10) unsigned NOT NULL DEFAULT 30,
  `gold_price` int(10) unsigned NOT NULL DEFAULT 250,
  `gold_currency` varchar(20) NOT NULL DEFAULT 'diamonds',
  `banner` varchar(255) DEFAULT NULL,
  `accent` varchar(7) NOT NULL DEFAULT '#f5b800',
  `published` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `prizes_awarded_at` datetime DEFAULT NULL,
  `discord_announced_at` datetime DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `octane_cms_bp_seasons_time` (`published`,`starts_at`,`ends_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_bp_xp_log wordt geschreven
DROP TABLE IF EXISTS `octane_cms_bp_xp_log`;
CREATE TABLE IF NOT EXISTS `octane_cms_bp_xp_log` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `season_id` int(10) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `xp` int(11) NOT NULL,
  `source` varchar(120) NOT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  KEY `octane_cms_bp_xp_user` (`season_id`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_changelog_entries wordt geschreven
DROP TABLE IF EXISTS `octane_cms_changelog_entries`;
CREATE TABLE IF NOT EXISTS `octane_cms_changelog_entries` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `release_id` bigint(20) unsigned NOT NULL,
  `type` varchar(30) NOT NULL DEFAULT 'feature',
  `title` varchar(150) NOT NULL,
  `body` varchar(2000) DEFAULT NULL,
  `position` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `octane_cms_changelog_entries_release` (`release_id`,`position`),
  KEY `octane_cms_changelog_entries_type` (`type`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_changelog_releases wordt geschreven
DROP TABLE IF EXISTS `octane_cms_changelog_releases`;
CREATE TABLE IF NOT EXISTS `octane_cms_changelog_releases` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `version` varchar(40) NOT NULL,
  `title` varchar(150) NOT NULL,
  `summary` varchar(1000) DEFAULT NULL,
  `area` varchar(60) NOT NULL DEFAULT 'Website',
  `status` varchar(30) NOT NULL DEFAULT 'stable',
  `released_on` date NOT NULL,
  `published` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `version` (`version`),
  KEY `octane_cms_changelog_releases_list` (`published`,`released_on`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_events wordt geschreven
DROP TABLE IF EXISTS `octane_cms_events`;
CREATE TABLE IF NOT EXISTS `octane_cms_events` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `title` varchar(120) NOT NULL,
  `description` varchar(2000) DEFAULT NULL,
  `category` varchar(40) NOT NULL DEFAULT 'event',
  `image` varchar(255) DEFAULT NULL,
  `room_id` int(10) unsigned DEFAULT NULL,
  `host` varchar(50) DEFAULT NULL,
  `starts_at` datetime NOT NULL,
  `ends_at` datetime DEFAULT NULL,
  `published` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `discord_announced_at` datetime DEFAULT NULL,
  `discord_started_at` datetime DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `octane_cms_events_list` (`published`,`starts_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_event_reminders wordt geschreven
DROP TABLE IF EXISTS `octane_cms_event_reminders`;
CREATE TABLE IF NOT EXISTS `octane_cms_event_reminders` (
  `event_id` bigint(20) unsigned NOT NULL,
  `user_id` int(10) unsigned NOT NULL,
  `locale` varchar(10) NOT NULL DEFAULT 'en',
  `sent_at` datetime DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`event_id`,`user_id`),
  KEY `octane_cms_event_reminders_user` (`user_id`),
  KEY `octane_cms_event_reminders_due` (`sent_at`,`event_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_migrations wordt geschreven
DROP TABLE IF EXISTS `octane_cms_migrations`;
CREATE TABLE IF NOT EXISTS `octane_cms_migrations` (
  `id` int(10) unsigned NOT NULL,
  `name` varchar(255) NOT NULL,
  `ran_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_sessions wordt geschreven
DROP TABLE IF EXISTS `octane_cms_sessions`;
CREATE TABLE IF NOT EXISTS `octane_cms_sessions` (
  `id` char(64) NOT NULL,
  `user_id` int(11) NOT NULL,
  `ip_address` varchar(45) NOT NULL DEFAULT '',
  `user_agent` varchar(255) NOT NULL DEFAULT '',
  `two_factor_passed` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` int(10) unsigned NOT NULL,
  `last_activity` int(10) unsigned NOT NULL,
  `expires_at` int(10) unsigned NOT NULL,
  PRIMARY KEY (`id`),
  KEY `octane_cms_sessions_user` (`user_id`),
  KEY `octane_cms_sessions_expires` (`expires_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_theme_designs wordt geschreven
DROP TABLE IF EXISTS `octane_cms_theme_designs`;
CREATE TABLE IF NOT EXISTS `octane_cms_theme_designs` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(100) NOT NULL,
  `slug` varchar(64) NOT NULL,
  `accent` char(7) NOT NULL,
  `secondary` char(7) NOT NULL,
  `surface` char(7) NOT NULL,
  `surface_raised` char(7) NOT NULL,
  `surface_deep` char(7) NOT NULL,
  `background` varchar(255) DEFAULT NULL,
  `logo` varchar(255) DEFAULT NULL,
  `starts_on` char(5) DEFAULT NULL,
  `ends_on` char(5) DEFAULT NULL,
  `priority` int(11) NOT NULL DEFAULT 0,
  `enabled` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `description` varchar(255) DEFAULT NULL,
  `schedule` varchar(10) NOT NULL DEFAULT 'yearly',
  `starts_at` datetime DEFAULT NULL,
  `ends_at` datetime DEFAULT NULL,
  `offer_title` varchar(100) DEFAULT NULL,
  `offer_text` varchar(500) DEFAULT NULL,
  `theme` varchar(64) NOT NULL DEFAULT '',
  `offer_key` char(36) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `slug` (`slug`)
) ENGINE=InnoDB AUTO_INCREMENT=14 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_two_factor wordt geschreven
DROP TABLE IF EXISTS `octane_cms_two_factor`;
CREATE TABLE IF NOT EXISTS `octane_cms_two_factor` (
  `user_id` int(11) NOT NULL,
  `last_step` bigint(20) NOT NULL DEFAULT -1,
  `failures` int(10) unsigned NOT NULL DEFAULT 0,
  `window_start` int(10) unsigned NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.octane_cms_user_designs wordt geschreven
DROP TABLE IF EXISTS `octane_cms_user_designs`;
CREATE TABLE IF NOT EXISTS `octane_cms_user_designs` (
  `user_id` int(10) unsigned NOT NULL,
  `mode` varchar(10) NOT NULL DEFAULT 'ask',
  `offer_key` char(36) DEFAULT NULL,
  `answer` varchar(10) DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.password_resets wordt geschreven
DROP TABLE IF EXISTS `password_resets`;
CREATE TABLE IF NOT EXISTS `password_resets` (
  `user_id` int(11) NOT NULL,
  `token` varchar(128) NOT NULL,
  `expires_at` timestamp NOT NULL,
  `created_ip` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`user_id`),
  UNIQUE KEY `idx_token` (`token`),
  UNIQUE KEY `idx_password_resets_user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.permissions wordt geschreven
DROP TABLE IF EXISTS `permissions`;
CREATE TABLE IF NOT EXISTS `permissions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `rank_name` varchar(25) NOT NULL,
  `hidden_rank` tinyint(1) NOT NULL DEFAULT 0,
  `badge` varchar(12) NOT NULL DEFAULT '',
  `job_description` varchar(255) NOT NULL DEFAULT 'Here to help',
  `staff_color` varchar(8) NOT NULL DEFAULT '#327fa8',
  `staff_background` varchar(255) NOT NULL DEFAULT 'staff-bg.png',
  `level` int(2) NOT NULL DEFAULT 1,
  `room_effect` int(11) NOT NULL DEFAULT 0,
  `log_commands` enum('0','1') NOT NULL DEFAULT '0',
  `prefix` varchar(5) NOT NULL,
  `prefix_color` varchar(7) NOT NULL,
  `acc_ads_background` enum('0','1') NOT NULL DEFAULT '0',
  `acc_ambassador` enum('0','1') NOT NULL DEFAULT '0',
  `acc_anychatcolor` enum('0','1') NOT NULL DEFAULT '0',
  `acc_anyroomowner` enum('0','1') NOT NULL DEFAULT '0',
  `acc_calendar_force` enum('0','1') NOT NULL DEFAULT '0',
  `acc_camera` enum('0','1') NOT NULL DEFAULT '0',
  `acc_can_stalk` enum('0','1') NOT NULL DEFAULT '0',
  `acc_catalog_ids` enum('0','1') NOT NULL DEFAULT '0',
  `acc_catalogfurni` enum('0','1') NOT NULL DEFAULT '0',
  `acc_chat_no_filter` enum('0','1') NOT NULL DEFAULT '0',
  `acc_chat_no_flood` enum('0','1') NOT NULL DEFAULT '0',
  `acc_chat_no_limit` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'People with this permission node are always heard and can see all chat in the room regarding of maximum hearing distance in the room settings (In game)',
  `acc_closedice_room` enum('0','1','2') NOT NULL DEFAULT '2',
  `acc_debug` enum('0','1') NOT NULL DEFAULT '0',
  `acc_empty_others` enum('0','1') NOT NULL DEFAULT '0',
  `acc_enable_others` enum('0','1') NOT NULL DEFAULT '0',
  `acc_enteranyroom` enum('0','1') NOT NULL DEFAULT '0',
  `acc_floorplan_editor` enum('0','1') NOT NULL DEFAULT '0',
  `acc_fullrooms` enum('0','1') NOT NULL DEFAULT '0',
  `acc_guild_admin` enum('0','1') NOT NULL DEFAULT '0',
  `acc_guildgate` enum('0','1') NOT NULL DEFAULT '0',
  `acc_helper_give_guide_tours` enum('0','1') NOT NULL DEFAULT '0',
  `acc_helper_judge_chat_reviews` enum('0','1') NOT NULL DEFAULT '0',
  `acc_helper_use_guide_tool` enum('0','1') NOT NULL DEFAULT '0',
  `acc_hide_ip` enum('0','1') NOT NULL DEFAULT '0',
  `acc_hide_mail` enum('0','1') NOT NULL DEFAULT '0',
  `acc_infinite_credits` enum('0','1') NOT NULL DEFAULT '0',
  `acc_infinite_friends` enum('0','1') NOT NULL DEFAULT '0',
  `acc_infinite_pixels` enum('0','1') NOT NULL DEFAULT '0',
  `acc_infinite_points` enum('0','1') NOT NULL DEFAULT '0',
  `acc_mimic_unredeemed` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_room_info` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_room_logs` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_ticket_q` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_user_alert` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_user_ban` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_user_kick` enum('0','1') NOT NULL DEFAULT '0',
  `acc_modtool_user_logs` enum('0','1') NOT NULL DEFAULT '0',
  `acc_moverotate` enum('0','1') NOT NULL DEFAULT '0',
  `acc_nomute` enum('0','1') NOT NULL DEFAULT '0',
  `acc_not_mimiced` enum('0','1') NOT NULL DEFAULT '0',
  `acc_placefurni` enum('0','1') NOT NULL DEFAULT '0',
  `acc_room_staff_tags` enum('0','1') NOT NULL DEFAULT '0',
  `acc_see_tentchat` enum('0','1') NOT NULL DEFAULT '0',
  `acc_see_whispers` enum('0','1') NOT NULL DEFAULT '0',
  `acc_staff_chat` enum('0','1') NOT NULL DEFAULT '0',
  `acc_staff_pick` enum('0','1') NOT NULL DEFAULT '0',
  `acc_superwired` enum('0','1') NOT NULL DEFAULT '0',
  `acc_supporttool` enum('0','1') NOT NULL DEFAULT '0',
  `acc_trade_anywhere` enum('0','1') NOT NULL DEFAULT '0',
  `acc_unignorable` enum('0','1') NOT NULL DEFAULT '0',
  `acc_unkickable` enum('0','1') NOT NULL DEFAULT '0',
  `acc_unlimited_bots` enum('0','1','2') NOT NULL DEFAULT '0' COMMENT 'Overrides the bot restriction to the inventory and room.',
  `acc_unlimited_pets` enum('0','1','2') NOT NULL DEFAULT '0' COMMENT 'Overrides the pet restriction to the inventory and room.',
  `acc_update_notifications` enum('0','1') NOT NULL DEFAULT '0',
  `auto_credits_amount` int(11) NOT NULL DEFAULT 0,
  `auto_gotw_amount` int(11) NOT NULL DEFAULT 0,
  `auto_pixels_amount` int(11) NOT NULL DEFAULT 0,
  `auto_points_amount` int(11) NOT NULL DEFAULT 0,
  `cmd_about` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_add_youtube_playlist` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_alert` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_allow_trading` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_badge` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_ban` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_blockalert` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_bots` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_brb` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_buildheight` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_bundle` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_buyroom` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_calendar` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_changename` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_chatcolor` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_closedice` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_commands` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_connect_camera` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_control` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_coords` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_credits` enum('0','1') NOT NULL DEFAULT '0',
  `cms_dance` enum('0','1') DEFAULT '0',
  `cmd_danceall` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_diagonal` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_disconnect` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_duckets` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_ejectall` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_empty_bots` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_empty_pets` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_empty` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_enable` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_event` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_faceless` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_fastwalk` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_filterword` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_freeze_bots` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_freeze` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_furnidata` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_gift` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_give_rank` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_ha` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_hal` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_hand_item` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_happyhour` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_hidewired` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_hug` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_invisible` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_ip_ban` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_kickall` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_kiss` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_machine_ban` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_massbadge` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_masscredits` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_massduckets` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_massgift` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_masspoints` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_mimic` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_moonwalk` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_multi` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_mute` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_nuke` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_pay` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_pet_info` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_pickall` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_plugins` enum('0','1') NOT NULL DEFAULT '1',
  `cmd_points` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_promote_offer` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_pull` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_push` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_redeem` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_reload_room` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_roomalert` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_roombadge` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_roomcredits` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_roomeffect` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_roomgift` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_roomitem` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_roommute` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_roompixels` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_roompoints` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_say_all` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_say` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_sellroom` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_set_poll` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_setmax` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_setpublic` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_setrotation` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_setspeed` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_setstate` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_shout_all` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_shout` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_shutdown` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_sitdown` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_slime` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_softkick` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_staffalert` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_staffonline` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_stalk` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_subscription` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_summon` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_summonrank` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_super_ban` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_superpull` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_take_badge` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_talk` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_teleport` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_transform` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_trash` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_unban` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_unload` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_unmute` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_achievements` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_all` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_bots` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_calendar` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_catalogue` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_chat_bubbles` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_config` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_guildparts` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_hotel_view` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_items` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_navigator` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_permissions` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_pet_data` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_plugins` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_polls` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_texts` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_wordfilter` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_update_youtube_playlists` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_userinfo` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_warp` enum('0','1') NOT NULL DEFAULT '0',
  `cmd_welcome` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_word_quiz` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_wordquiz` enum('0','1','2') NOT NULL DEFAULT '0',
  `acc_mention` enum('0','1','2') NOT NULL DEFAULT '0',
  `cmd_kill` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_hoverboard` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_disable_effects` enum('0','1','2') NOT NULL DEFAULT '2',
  `cmd_explain` enum('0','1','2') NOT NULL DEFAULT '1',
  `cmd_set` enum('0','1','2') NOT NULL DEFAULT '1',
  `kiss_cmd` enum('0','1','2') NOT NULL DEFAULT '0',
  `soundboard_cooldown_seconds` int(11) NOT NULL DEFAULT 60,
  `acc_soundboard_manage` enum('0','1') NOT NULL DEFAULT '0',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=9 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.permission_audit wordt geschreven
DROP TABLE IF EXISTS `permission_audit`;
CREATE TABLE IF NOT EXISTS `permission_audit` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.permission_definitions wordt geschreven
DROP TABLE IF EXISTS `permission_definitions`;
CREATE TABLE IF NOT EXISTS `permission_definitions` (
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
  `rank_8` tinyint(3) unsigned NOT NULL DEFAULT 0,
  PRIMARY KEY (`permission_key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.permission_ranks wordt geschreven
DROP TABLE IF EXISTS `permission_ranks`;
CREATE TABLE IF NOT EXISTS `permission_ranks` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_actions wordt geschreven
DROP TABLE IF EXISTS `pet_actions`;
CREATE TABLE IF NOT EXISTS `pet_actions` (
  `pet_type` int(2) NOT NULL AUTO_INCREMENT,
  `pet_name` varchar(32) NOT NULL,
  `offspring_type` int(3) NOT NULL DEFAULT -1,
  `happy_actions` varchar(100) NOT NULL DEFAULT '',
  `tired_actions` varchar(100) NOT NULL DEFAULT '',
  `random_actions` varchar(100) NOT NULL DEFAULT '',
  `can_swim` enum('1','0') DEFAULT '0',
  PRIMARY KEY (`pet_type`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=40 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci PAGE_CHECKSUM=1 ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_breeding wordt geschreven
DROP TABLE IF EXISTS `pet_breeding`;
CREATE TABLE IF NOT EXISTS `pet_breeding` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `pet_id` int(2) NOT NULL,
  `offspring_id` int(2) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=6 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_breeding_races wordt geschreven
DROP TABLE IF EXISTS `pet_breeding_races`;
CREATE TABLE IF NOT EXISTS `pet_breeding_races` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `pet_type` int(2) NOT NULL,
  `rarity_level` int(2) NOT NULL,
  `breed` int(2) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=101 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_breeds wordt geschreven
DROP TABLE IF EXISTS `pet_breeds`;
CREATE TABLE IF NOT EXISTS `pet_breeds` (
  `race` int(11) NOT NULL,
  `color_one` int(11) NOT NULL,
  `color_two` int(11) NOT NULL,
  `has_color_one` enum('0','1') NOT NULL DEFAULT '0',
  `has_color_two` enum('0','1') NOT NULL DEFAULT '0',
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  UNIQUE KEY `idx_name` (`race`,`color_one`,`color_two`,`has_color_one`,`has_color_two`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_commands wordt geschreven
DROP TABLE IF EXISTS `pet_commands`;
CREATE TABLE IF NOT EXISTS `pet_commands` (
  `pet_id` int(11) NOT NULL,
  `command_id` int(11) NOT NULL
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_commands_data wordt geschreven
DROP TABLE IF EXISTS `pet_commands_data`;
CREATE TABLE IF NOT EXISTS `pet_commands_data` (
  `command_id` int(3) NOT NULL,
  `text` varchar(25) NOT NULL,
  `required_level` int(2) NOT NULL,
  `reward_xp` int(3) NOT NULL DEFAULT 5,
  `cost_happiness` int(11) NOT NULL DEFAULT 0,
  `cost_energy` int(3) NOT NULL DEFAULT 0,
  PRIMARY KEY (`command_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci PAGE_CHECKSUM=1 ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_items wordt geschreven
DROP TABLE IF EXISTS `pet_items`;
CREATE TABLE IF NOT EXISTS `pet_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `pet_id` int(11) NOT NULL COMMENT 'Leave 0 to have it affect all pet types.',
  `item_id` int(11) NOT NULL COMMENT 'Item id of a item having one of the following interactions: nest, pet_food, pet_drink',
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.pet_vocals wordt geschreven
DROP TABLE IF EXISTS `pet_vocals`;
CREATE TABLE IF NOT EXISTS `pet_vocals` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `pet_id` int(11) NOT NULL DEFAULT 0 COMMENT 'Leave 0 to have it apply to all pet types.',
  `type` enum('DISOBEY','DRINKING','EATING','GENERIC_HAPPY','GENERIC_NEUTRAL','GENERIC_SAD','GREET_OWNER','HUNGRY','LEVEL_UP','MUTED','PLAYFUL','SLEEPING','THIRSTY','TIRED','UNKNOWN_COMMAND') NOT NULL DEFAULT 'GENERIC_HAPPY',
  `message` varchar(150) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=120 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.polls wordt geschreven
DROP TABLE IF EXISTS `polls`;
CREATE TABLE IF NOT EXISTS `polls` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `title` varchar(255) NOT NULL DEFAULT 'Hey! We''d appreciate it if you could take some time to answer these questions. It will help improve our hotel.',
  `thanks_message` varchar(255) NOT NULL,
  `reward_badge` varchar(10) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.polls_answers wordt geschreven
DROP TABLE IF EXISTS `polls_answers`;
CREATE TABLE IF NOT EXISTS `polls_answers` (
  `poll_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `question_id` int(11) NOT NULL,
  `answer` varchar(255) NOT NULL,
  UNIQUE KEY `unique_index` (`poll_id`,`user_id`,`question_id`) USING BTREE,
  KEY `fk_pa_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.polls_questions wordt geschreven
DROP TABLE IF EXISTS `polls_questions`;
CREATE TABLE IF NOT EXISTS `polls_questions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `parent_id` int(11) NOT NULL DEFAULT 0,
  `poll_id` int(11) NOT NULL,
  `order` int(11) NOT NULL,
  `question` varchar(255) NOT NULL,
  `type` int(11) NOT NULL DEFAULT 2,
  `min_selections` int(11) NOT NULL DEFAULT 1,
  `options` varchar(255) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `fk_pq_poll` (`poll_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.quests wordt geschreven
DROP TABLE IF EXISTS `quests`;
CREATE TABLE IF NOT EXISTS `quests` (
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
  PRIMARY KEY (`id`),
  UNIQUE KEY `uq_quests_campaign_code` (`campaign_code`,`code`)
) ENGINE=InnoDB AUTO_INCREMENT=36 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.random_words wordt geschreven
DROP TABLE IF EXISTS `random_words`;
CREATE TABLE IF NOT EXISTS `random_words` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `word` varchar(255) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=421 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.recycler_prizes wordt geschreven
DROP TABLE IF EXISTS `recycler_prizes`;
CREATE TABLE IF NOT EXISTS `recycler_prizes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `rarity` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `chat_style_id` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=20 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.referrals wordt geschreven
DROP TABLE IF EXISTS `referrals`;
CREATE TABLE IF NOT EXISTS `referrals` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `referred_user_id` bigint(20) unsigned NOT NULL,
  `referred_user_ip` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `referrals_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.reward_tracks wordt geschreven
DROP TABLE IF EXISTS `reward_tracks`;
CREATE TABLE IF NOT EXISTS `reward_tracks` (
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
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.reward_track_prizes wordt geschreven
DROP TABLE IF EXISTS `reward_track_prizes`;
CREATE TABLE IF NOT EXISTS `reward_track_prizes` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.reward_track_tasks wordt geschreven
DROP TABLE IF EXISTS `reward_track_tasks`;
CREATE TABLE IF NOT EXISTS `reward_track_tasks` (
  `track_id` varchar(64) NOT NULL,
  `id` varchar(64) NOT NULL,
  `action_type` varchar(64) NOT NULL,
  `parameter` varchar(255) NOT NULL DEFAULT '',
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  `sort_order` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`track_id`,`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.reward_track_task_levels wordt geschreven
DROP TABLE IF EXISTS `reward_track_task_levels`;
CREATE TABLE IF NOT EXISTS `reward_track_task_levels` (
  `track_id` varchar(64) NOT NULL,
  `task_id` varchar(64) NOT NULL,
  `level` int(11) NOT NULL,
  `required_count` int(11) NOT NULL DEFAULT 1,
  `points_reward` int(11) NOT NULL DEFAULT 0,
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`track_id`,`task_id`,`level`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.reward_track_texts wordt geschreven
DROP TABLE IF EXISTS `reward_track_texts`;
CREATE TABLE IF NOT EXISTS `reward_track_texts` (
  `track_id` varchar(64) NOT NULL,
  `text_key` varchar(128) NOT NULL,
  `value` varchar(1000) NOT NULL DEFAULT '',
  PRIMARY KEY (`track_id`,`text_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.rooms wordt geschreven
DROP TABLE IF EXISTS `rooms`;
CREATE TABLE IF NOT EXISTS `rooms` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `owner_id` int(11) NOT NULL DEFAULT 0,
  `owner_name` varchar(25) NOT NULL DEFAULT '',
  `name` varchar(60) NOT NULL DEFAULT '',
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
  `thickness_wall` int(1) NOT NULL DEFAULT 0,
  `wall_height` int(2) NOT NULL DEFAULT -1,
  `thickness_floor` int(1) NOT NULL DEFAULT 0,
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
  `roller_speed` int(3) NOT NULL DEFAULT 4,
  `promoted` enum('0','1') NOT NULL DEFAULT '0',
  `trade_mode` int(11) NOT NULL DEFAULT 2,
  `move_diagonally` enum('0','1') NOT NULL DEFAULT '1',
  `allow_underpass` enum('0','1') NOT NULL DEFAULT '0',
  `idle_sleep_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `idle_sleep_timeout_seconds` int(11) NOT NULL DEFAULT 0,
  `idle_autokick_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `idle_autokick_timeout_seconds` int(11) NOT NULL DEFAULT 0,
  `builders_club_trial_locked` tinyint(1) NOT NULL DEFAULT 0,
  `builders_club_original_state` varchar(16) NOT NULL DEFAULT 'open',
  `jukebox_active` enum('0','1') NOT NULL DEFAULT '0',
  `hidewired` enum('0','1') NOT NULL DEFAULT '0',
  `is_forsale` enum('0','1','2') NOT NULL DEFAULT '0',
  `youtube_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `soundboard_enabled` tinyint(1) NOT NULL DEFAULT 0,
  `date_created` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `owner_id` (`owner_id`) USING BTREE,
  KEY `guild_id` (`guild_id`) USING BTREE,
  KEY `category` (`category`) USING BTREE,
  KEY `public_status` (`is_public`,`is_staff_picked`) USING BTREE,
  KEY `togehter_data` (`name`,`owner_name`,`guild_id`) USING BTREE,
  KEY `tags` (`tags`(333)) USING BTREE,
  KEY `state` (`state`) USING BTREE,
  KEY `description` (`description`(333)) USING BTREE,
  KEY `users` (`users`) USING BTREE,
  FULLTEXT KEY `owner_name` (`owner_name`),
  CONSTRAINT `fk_rooms_owner` FOREIGN KEY (`owner_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB AUTO_INCREMENT=9278 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_bans wordt geschreven
DROP TABLE IF EXISTS `room_bans`;
CREATE TABLE IF NOT EXISTS `room_bans` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `ends` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_room_bans_user_id` (`user_id`),
  KEY `idx_room_bans_room_user_ends` (`room_id`,`user_id`,`ends`),
  KEY `idx_room_bans_ends` (`ends`)
) ENGINE=InnoDB AUTO_INCREMENT=162 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_competitions wordt geschreven
DROP TABLE IF EXISTS `room_competitions`;
CREATE TABLE IF NOT EXISTS `room_competitions` (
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
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_competition_entries wordt geschreven
DROP TABLE IF EXISTS `room_competition_entries`;
CREATE TABLE IF NOT EXISTS `room_competition_entries` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `competition_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  `submitted_at` int(11) NOT NULL DEFAULT 0,
  `user_id` int(11) NOT NULL,
  `votes` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `competition_room` (`competition_id`,`room_id`),
  UNIQUE KEY `competition_user` (`competition_id`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_competition_votes wordt geschreven
DROP TABLE IF EXISTS `room_competition_votes`;
CREATE TABLE IF NOT EXISTS `room_competition_votes` (
  `competition_id` int(11) NOT NULL,
  `entry_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `voted_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`competition_id`,`entry_id`,`user_id`),
  KEY `competition_user` (`competition_id`,`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_enter_log wordt geschreven
DROP TABLE IF EXISTS `room_enter_log`;
CREATE TABLE IF NOT EXISTS `room_enter_log` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  `exit_timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `room_enter_log_room_id` (`room_id`) USING BTREE,
  KEY `room_enter_log_user_entry` (`user_id`,`timestamp`) USING BTREE,
  KEY `idx_rel_user_room` (`user_id`,`room_id`)
) ENGINE=InnoDB AUTO_INCREMENT=296928 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_furni_wired_variables wordt geschreven
DROP TABLE IF EXISTS `room_furni_wired_variables`;
CREATE TABLE IF NOT EXISTS `room_furni_wired_variables` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_game_scores wordt geschreven
DROP TABLE IF EXISTS `room_game_scores`;
CREATE TABLE IF NOT EXISTS `room_game_scores` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(32) NOT NULL,
  `game_start_timestamp` int(11) NOT NULL,
  `game_name` varchar(64) NOT NULL DEFAULT '',
  `user_id` int(11) NOT NULL,
  `team_id` int(11) NOT NULL,
  `score` int(11) NOT NULL,
  `team_score` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_rgs_room_ts` (`room_id`,`game_start_timestamp`),
  KEY `idx_rgs_user` (`user_id`)
) ENGINE=InnoDB AUTO_INCREMENT=114761 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_models wordt geschreven
DROP TABLE IF EXISTS `room_models`;
CREATE TABLE IF NOT EXISTS `room_models` (
  `name` varchar(100) NOT NULL,
  `door_x` int(11) NOT NULL,
  `door_y` int(11) NOT NULL,
  `door_dir` int(4) NOT NULL DEFAULT 2,
  `heightmap` mediumtext NOT NULL,
  `public_items` mediumtext NOT NULL,
  `club_only` enum('0','1') NOT NULL DEFAULT '0',
  PRIMARY KEY (`name`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_models_custom wordt geschreven
DROP TABLE IF EXISTS `room_models_custom`;
CREATE TABLE IF NOT EXISTS `room_models_custom` (
  `id` int(11) NOT NULL,
  `name` varchar(100) NOT NULL,
  `door_x` int(11) NOT NULL,
  `door_y` int(11) NOT NULL,
  `door_dir` int(11) NOT NULL,
  `heightmap` mediumtext NOT NULL,
  UNIQUE KEY `id` (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_mutes wordt geschreven
DROP TABLE IF EXISTS `room_mutes`;
CREATE TABLE IF NOT EXISTS `room_mutes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `ends` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_room_mutes_room_id` (`room_id`),
  KEY `idx_room_mutes_user_id` (`user_id`),
  KEY `idx_room_mutes_ends` (`ends`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_promotions wordt geschreven
DROP TABLE IF EXISTS `room_promotions`;
CREATE TABLE IF NOT EXISTS `room_promotions` (
  `room_id` int(11) NOT NULL,
  `title` varchar(127) NOT NULL,
  `description` varchar(1024) NOT NULL,
  `end_timestamp` int(11) NOT NULL DEFAULT 0,
  `start_timestamp` int(11) NOT NULL DEFAULT -1,
  `category` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `room_id` (`room_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_raid_incidents wordt geschreven
DROP TABLE IF EXISTS `room_raid_incidents`;
CREATE TABLE IF NOT EXISTS `room_raid_incidents` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_raid_protection wordt geschreven
DROP TABLE IF EXISTS `room_raid_protection`;
CREATE TABLE IF NOT EXISTS `room_raid_protection` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_rights wordt geschreven
DROP TABLE IF EXISTS `room_rights`;
CREATE TABLE IF NOT EXISTS `room_rights` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `room_id` (`room_id`),
  KEY `fk_rrights_user` (`user_id`),
  KEY `idx_room_rights_room_user` (`room_id`,`user_id`),
  KEY `idx_room_rights_user_room` (`user_id`,`room_id`)
) ENGINE=InnoDB AUTO_INCREMENT=1721 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_templates wordt geschreven
DROP TABLE IF EXISTS `room_templates`;
CREATE TABLE IF NOT EXISTS `room_templates` (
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
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_templates_items wordt geschreven
DROP TABLE IF EXISTS `room_templates_items`;
CREATE TABLE IF NOT EXISTS `room_templates_items` (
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
) ENGINE=InnoDB AUTO_INCREMENT=13 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_trade_log wordt geschreven
DROP TABLE IF EXISTS `room_trade_log`;
CREATE TABLE IF NOT EXISTS `room_trade_log` (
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
) ENGINE=InnoDB AUTO_INCREMENT=3485 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_trade_log_items wordt geschreven
DROP TABLE IF EXISTS `room_trade_log_items`;
CREATE TABLE IF NOT EXISTS `room_trade_log_items` (
  `id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  UNIQUE KEY `id` (`id`,`item_id`,`user_id`) USING BTREE,
  KEY `user_id` (`user_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_trax wordt geschreven
DROP TABLE IF EXISTS `room_trax`;
CREATE TABLE IF NOT EXISTS `room_trax` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `room_id` int(11) NOT NULL,
  `trax_item_id` int(11) NOT NULL,
  `playing_item_id` int(11) NOT NULL DEFAULT 0,
  `playing_position_ms` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `fk_rtrax_room` (`room_id`),
  KEY `idx_room_trax_room_item` (`room_id`,`trax_item_id`)
) ENGINE=InnoDB AUTO_INCREMENT=71 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=COMPACT;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_user_wired_variables wordt geschreven
DROP TABLE IF EXISTS `room_user_wired_variables`;
CREATE TABLE IF NOT EXISTS `room_user_wired_variables` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_votes wordt geschreven
DROP TABLE IF EXISTS `room_votes`;
CREATE TABLE IF NOT EXISTS `room_votes` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uniq_room_votes_user_room` (`user_id`,`room_id`),
  KEY `idx_room_votes_room_id` (`room_id`)
) ENGINE=InnoDB AUTO_INCREMENT=700 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_wired_array_entries wordt geschreven
DROP TABLE IF EXISTS `room_wired_array_entries`;
CREATE TABLE IF NOT EXISTS `room_wired_array_entries` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_wired_array_values wordt geschreven
DROP TABLE IF EXISTS `room_wired_array_values`;
CREATE TABLE IF NOT EXISTS `room_wired_array_values` (
  `room_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `owner_type` tinyint(4) NOT NULL,
  `owner_id` int(11) NOT NULL,
  `logical_length` int(11) NOT NULL DEFAULT 0,
  `version` bigint(20) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`,`variable_item_id`,`owner_type`,`owner_id`),
  KEY `idx_room_wired_array_owner` (`room_id`,`owner_type`,`owner_id`),
  CONSTRAINT `chk_room_wired_array_owner_type` CHECK (`owner_type` between 0 and 2),
  CONSTRAINT `chk_room_wired_array_length` CHECK (`logical_length` between 0 and 2048),
  CONSTRAINT `chk_room_wired_array_version` CHECK (`version` >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_wired_settings wordt geschreven
DROP TABLE IF EXISTS `room_wired_settings`;
CREATE TABLE IF NOT EXISTS `room_wired_settings` (
  `room_id` int(11) NOT NULL,
  `inspect_mask` int(11) NOT NULL DEFAULT 0 COMMENT 'Bitmask for who can open and inspect Wired in the room. 1=everyone, 2=users with rights, 4=group members, 8=group admins.',
  `modify_mask` int(11) NOT NULL DEFAULT 0 COMMENT 'Bitmask for who can modify Wired in the room. 2=users with rights, 4=group members, 8=group admins.',
  `timezone` varchar(64) NOT NULL DEFAULT '',
  PRIMARY KEY (`room_id`),
  CONSTRAINT `fk_room_wired_settings_room_id` FOREIGN KEY (`room_id`) REFERENCES `rooms` (`id`) ON DELETE CASCADE ON UPDATE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_wired_variables wordt geschreven
DROP TABLE IF EXISTS `room_wired_variables`;
CREATE TABLE IF NOT EXISTS `room_wired_variables` (
  `room_id` int(11) NOT NULL,
  `variable_item_id` int(11) NOT NULL,
  `value` int(11) NOT NULL DEFAULT 0,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`room_id`,`variable_item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.room_wordfilter wordt geschreven
DROP TABLE IF EXISTS `room_wordfilter`;
CREATE TABLE IF NOT EXISTS `room_wordfilter` (
  `room_id` int(11) NOT NULL,
  `word` varchar(25) NOT NULL,
  UNIQUE KEY `unique_index` (`room_id`,`word`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.sanctions wordt geschreven
DROP TABLE IF EXISTS `sanctions`;
CREATE TABLE IF NOT EXISTS `sanctions` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `habbo_id` int(11) NOT NULL DEFAULT 0,
  `sanction_level` int(11) NOT NULL DEFAULT 0,
  `probation_timestamp` int(32) NOT NULL DEFAULT 0,
  `reason` varchar(255) NOT NULL DEFAULT '',
  `trade_locked_until` int(32) NOT NULL DEFAULT 0,
  `is_muted` tinyint(1) NOT NULL DEFAULT 0,
  `mute_duration` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_sanctions_habbo_id` (`habbo_id`,`id`),
  KEY `idx_sanctions_habbo_trade_lock` (`habbo_id`,`trade_locked_until`)
) ENGINE=InnoDB AUTO_INCREMENT=89 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.sanction_levels wordt geschreven
DROP TABLE IF EXISTS `sanction_levels`;
CREATE TABLE IF NOT EXISTS `sanction_levels` (
  `level` int(1) NOT NULL,
  `type` enum('ALERT','BAN','MUTE') NOT NULL,
  `hour_length` int(12) NOT NULL,
  `probation_days` int(12) NOT NULL,
  PRIMARY KEY (`level`),
  CONSTRAINT `level` CHECK (`level` <= 7)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.session_recovery_tickets wordt geschreven
DROP TABLE IF EXISTS `session_recovery_tickets`;
CREATE TABLE IF NOT EXISTS `session_recovery_tickets` (
  `user_id` int(11) NOT NULL,
  `token_hash` binary(32) NOT NULL,
  `issued_at` timestamp(3) NOT NULL,
  `recoverable_until` timestamp(3) NULL DEFAULT NULL,
  `consumed_at` timestamp(3) NULL DEFAULT NULL,
  PRIMARY KEY (`user_id`),
  UNIQUE KEY `uq_session_recovery_token_hash` (`token_hash`),
  KEY `idx_session_recovery_expiry` (`recoverable_until`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.soundboard_sounds wordt geschreven
DROP TABLE IF EXISTS `soundboard_sounds`;
CREATE TABLE IF NOT EXISTS `soundboard_sounds` (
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
) ENGINE=InnoDB AUTO_INCREMENT=16 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.soundtracks wordt geschreven
DROP TABLE IF EXISTS `soundtracks`;
CREATE TABLE IF NOT EXISTS `soundtracks` (
  `id` int(6) NOT NULL AUTO_INCREMENT,
  `code` varchar(32) NOT NULL,
  `name` varchar(100) NOT NULL,
  `author` varchar(50) NOT NULL,
  `track` longtext NOT NULL,
  `length` int(4) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=187 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.special_enables wordt geschreven
DROP TABLE IF EXISTS `special_enables`;
CREATE TABLE IF NOT EXISTS `special_enables` (
  `effect_id` int(5) NOT NULL,
  `min_rank` int(2) NOT NULL,
  UNIQUE KEY `effect_id` (`effect_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.special_items_free_claims wordt geschreven
DROP TABLE IF EXISTS `special_items_free_claims`;
CREATE TABLE IF NOT EXISTS `special_items_free_claims` (
  `claim_id` varchar(64) NOT NULL,
  `item_id` int(11) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`claim_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.special_items_free_claim_choices wordt geschreven
DROP TABLE IF EXISTS `special_items_free_claim_choices`;
CREATE TABLE IF NOT EXISTS `special_items_free_claim_choices` (
  `claim_id` varchar(64) NOT NULL,
  `choice` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `pet_type` int(11) NOT NULL DEFAULT -1,
  `pet_breed` int(11) NOT NULL DEFAULT 0,
  `pet_name` varchar(32) NOT NULL DEFAULT '',
  `badge_code` varchar(32) NOT NULL DEFAULT '',
  PRIMARY KEY (`claim_id`,`choice`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.support_cfh_categories wordt geschreven
DROP TABLE IF EXISTS `support_cfh_categories`;
CREATE TABLE IF NOT EXISTS `support_cfh_categories` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name_internal` varchar(255) DEFAULT NULL,
  `name_external` varchar(255) DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=7 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.support_cfh_topics wordt geschreven
DROP TABLE IF EXISTS `support_cfh_topics`;
CREATE TABLE IF NOT EXISTS `support_cfh_topics` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `category_id` int(11) DEFAULT NULL,
  `name_internal` varchar(255) DEFAULT NULL,
  `name_external` varchar(255) DEFAULT NULL,
  `action` enum('mods','auto_ignore','auto_reply') DEFAULT 'mods',
  `ignore_target` enum('0','1') NOT NULL DEFAULT '0',
  `auto_reply` mediumtext DEFAULT NULL,
  `default_sanction` int(3) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_cfh_topics_category_id` (`category_id`)
) ENGINE=InnoDB AUTO_INCREMENT=552 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.support_issue_categories wordt geschreven
DROP TABLE IF EXISTS `support_issue_categories`;
CREATE TABLE IF NOT EXISTS `support_issue_categories` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL DEFAULT 'PII',
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=Aria AUTO_INCREMENT=3 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci PAGE_CHECKSUM=1 ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.support_issue_presets wordt geschreven
DROP TABLE IF EXISTS `support_issue_presets`;
CREATE TABLE IF NOT EXISTS `support_issue_presets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `category` int(11) NOT NULL DEFAULT 1,
  `name` varchar(100) NOT NULL DEFAULT '',
  `message` varchar(300) NOT NULL DEFAULT '',
  `reminder` varchar(100) NOT NULL,
  `ban_for` int(11) NOT NULL DEFAULT 0 COMMENT '100000 = perm ban',
  `mute_for` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `category` (`category`)
) ENGINE=InnoDB AUTO_INCREMENT=12 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.support_presets wordt geschreven
DROP TABLE IF EXISTS `support_presets`;
CREATE TABLE IF NOT EXISTS `support_presets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `type` enum('user','room') NOT NULL DEFAULT 'user',
  `preset` varchar(200) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB AUTO_INCREMENT=5 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.support_tickets wordt geschreven
DROP TABLE IF EXISTS `support_tickets`;
CREATE TABLE IF NOT EXISTS `support_tickets` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `state` int(11) NOT NULL DEFAULT 0,
  `type` int(2) NOT NULL DEFAULT 1,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  `score` int(11) NOT NULL DEFAULT 0,
  `sender_id` int(11) NOT NULL DEFAULT 0,
  `reported_id` int(11) NOT NULL DEFAULT 0,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `mod_id` int(11) NOT NULL DEFAULT 0,
  `issue` varchar(500) NOT NULL DEFAULT '',
  `category` int(3) NOT NULL DEFAULT 0,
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
  KEY `idx_tickets_sender_id` (`sender_id`),
  KEY `idx_tickets_reported_id` (`reported_id`),
  KEY `idx_tickets_mod_id` (`mod_id`),
  KEY `idx_tickets_room_id` (`room_id`),
  KEY `sender_timestamp` (`sender_id`,`timestamp`)
) ENGINE=InnoDB AUTO_INCREMENT=41 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.taggables wordt geschreven
DROP TABLE IF EXISTS `taggables`;
CREATE TABLE IF NOT EXISTS `taggables` (
  `tag_id` bigint(20) unsigned NOT NULL,
  `taggable_type` varchar(255) NOT NULL,
  `taggable_id` bigint(20) unsigned NOT NULL,
  KEY `taggables_taggable_type_taggable_id_index` (`taggable_type`,`taggable_id`),
  KEY `taggables_tag` (`tag_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.tags wordt geschreven
DROP TABLE IF EXISTS `tags`;
CREATE TABLE IF NOT EXISTS `tags` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `background_color` varchar(10) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.trax_playlist wordt geschreven
DROP TABLE IF EXISTS `trax_playlist`;
CREATE TABLE IF NOT EXISTS `trax_playlist` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `trax_item_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=92 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=COMPACT;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.treasure_hunts wordt geschreven
DROP TABLE IF EXISTS `treasure_hunts`;
CREATE TABLE IF NOT EXISTS `treasure_hunts` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.treasure_hunt_finds wordt geschreven
DROP TABLE IF EXISTS `treasure_hunt_finds`;
CREATE TABLE IF NOT EXISTS `treasure_hunt_finds` (
  `hunt_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `item_id` int(11) NOT NULL,
  `found_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`hunt_id`,`user_id`,`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.treasure_hunt_items wordt geschreven
DROP TABLE IF EXISTS `treasure_hunt_items`;
CREATE TABLE IF NOT EXISTS `treasure_hunt_items` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `hunt_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL DEFAULT 0,
  `item_id` int(11) NOT NULL,
  `enabled` tinyint(1) NOT NULL DEFAULT 1,
  PRIMARY KEY (`id`),
  UNIQUE KEY `item_id` (`item_id`),
  KEY `hunt_id` (`hunt_id`,`enabled`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.treasure_hunt_progress wordt geschreven
DROP TABLE IF EXISTS `treasure_hunt_progress`;
CREATE TABLE IF NOT EXISTS `treasure_hunt_progress` (
  `hunt_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `steps_completed` int(11) NOT NULL DEFAULT 0,
  `completed` tinyint(1) NOT NULL DEFAULT 0,
  `completed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`hunt_id`,`user_id`),
  KEY `completed` (`hunt_id`,`completed`,`completed_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.ui_news wordt geschreven
DROP TABLE IF EXISTS `ui_news`;
CREATE TABLE IF NOT EXISTS `ui_news` (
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
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users wordt geschreven
DROP TABLE IF EXISTS `users`;
CREATE TABLE IF NOT EXISTS `users` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `username` varchar(25) NOT NULL,
  `real_name` varchar(25) DEFAULT '',
  `password` varchar(64) NOT NULL,
  `mail` varchar(500) DEFAULT NULL,
  `mail_verified` enum('0','1') NOT NULL DEFAULT '0',
  `account_created` int(11) DEFAULT NULL,
  `account_day_of_birth` int(11) NOT NULL DEFAULT 0,
  `last_login` int(11) NOT NULL DEFAULT 0,
  `last_online` int(11) NOT NULL DEFAULT 0,
  `motto` varchar(127) NOT NULL DEFAULT 'I ♥ Camwijs',
  `look` varchar(256) NOT NULL DEFAULT 'hr-115-42.hd-195-19.ch-3030-82.lg-275-1408.fa-1201.ca-1804-64',
  `gender` enum('M','F') NOT NULL DEFAULT 'M',
  `rank` int(2) NOT NULL DEFAULT 1,
  `rank_expires_at` timestamp NULL DEFAULT NULL,
  `credits` int(11) NOT NULL DEFAULT 7500,
  `pixels` int(11) NOT NULL DEFAULT 500,
  `points` int(11) NOT NULL DEFAULT 10,
  `online` enum('0','1','2') NOT NULL DEFAULT '0',
  `auth_ticket` varchar(128) NOT NULL DEFAULT '',
  `auth_ticket_expires_at` timestamp NULL DEFAULT NULL,
  `remember_token_hash` varchar(64) NOT NULL DEFAULT '',
  `remember_token_expires_at` int(11) unsigned NOT NULL DEFAULT 0,
  `access_token_version` bigint(20) NOT NULL DEFAULT 0,
  `ip_register` varchar(45) NOT NULL,
  `ip_current` varchar(45) NOT NULL COMMENT 'Have your CMS update this IP. If you do not do this IP banning won''t work!',
  `machine_id` varchar(64) NOT NULL DEFAULT '',
  `home_room` int(32) NOT NULL DEFAULT 0,
  `secret_key` varchar(40) DEFAULT NULL,
  `extra_rank` int(2) DEFAULT NULL,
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
  `pincode` varchar(11) DEFAULT NULL,
  `two_factor_secret` text DEFAULT NULL,
  `two_factor_recovery_codes` text DEFAULT NULL,
  `two_factor_confirmed_at` timestamp NULL DEFAULT NULL,
  `referral_code` varchar(255) DEFAULT NULL,
  `hidden_staff` tinyint(1) NOT NULL DEFAULT 0,
  `website_balance` int(11) NOT NULL DEFAULT 0,
  `team_id` bigint(20) unsigned DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `username` (`username`) USING BTREE,
  KEY `online` (`online`),
  KEY `ip_register` (`ip_register`,`ip_current`,`id`),
  KEY `idx_users_auth_ticket` (`auth_ticket`),
  KEY `idx_users_remember_token_hash` (`remember_token_hash`),
  KEY `idx_users_mail` (`mail`)
) ENGINE=InnoDB AUTO_INCREMENT=11637 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_bin ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_achievements wordt geschreven
DROP TABLE IF EXISTS `users_achievements`;
CREATE TABLE IF NOT EXISTS `users_achievements` (
  `user_id` int(32) NOT NULL,
  `achievement_name` varchar(255) NOT NULL,
  `progress` int(11) NOT NULL DEFAULT 1,
  UNIQUE KEY `uq_users_achievements_user_achievement` (`user_id`,`achievement_name`),
  KEY `user_id_And_achievement` (`user_id`,`achievement_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_achievements_queue wordt geschreven
DROP TABLE IF EXISTS `users_achievements_queue`;
CREATE TABLE IF NOT EXISTS `users_achievements_queue` (
  `user_id` int(11) NOT NULL,
  `achievement_id` int(11) NOT NULL,
  `amount` int(11) NOT NULL,
  UNIQUE KEY `unique_index` (`user_id`,`achievement_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_badges wordt geschreven
DROP TABLE IF EXISTS `users_badges`;
CREATE TABLE IF NOT EXISTS `users_badges` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `slot_id` int(11) NOT NULL DEFAULT 0,
  `badge_code` varchar(128) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  UNIQUE KEY `uq_users_badges_user_badge` (`user_id`,`badge_code`),
  KEY `slot_id` (`slot_id`,`user_id`),
  KEY `badge_code` (`user_id`,`badge_code`),
  KEY `idx_users_badges_user_badge_slot` (`user_id`,`badge_code`,`slot_id`),
  KEY `idx_users_badges_badge_user` (`badge_code`,`user_id`)
) ENGINE=InnoDB AUTO_INCREMENT=1923 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_blocked wordt geschreven
DROP TABLE IF EXISTS `users_blocked`;
CREATE TABLE IF NOT EXISTS `users_blocked` (
  `user_id` int(11) NOT NULL,
  `target_id` int(11) NOT NULL,
  PRIMARY KEY (`user_id`,`target_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_catalog_new_additions wordt geschreven
DROP TABLE IF EXISTS `users_catalog_new_additions`;
CREATE TABLE IF NOT EXISTS `users_catalog_new_additions` (
  `user_id` int(11) NOT NULL,
  `last_seen_offer_id` int(11) NOT NULL DEFAULT 0,
  `seen_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_chat_styles wordt geschreven
DROP TABLE IF EXISTS `users_chat_styles`;
CREATE TABLE IF NOT EXISTS `users_chat_styles` (
  `user_id` int(11) NOT NULL,
  `style_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`style_id`),
  KEY `style_id` (`style_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_clothing wordt geschreven
DROP TABLE IF EXISTS `users_clothing`;
CREATE TABLE IF NOT EXISTS `users_clothing` (
  `user_id` int(11) NOT NULL,
  `clothing_id` int(11) NOT NULL,
  UNIQUE KEY `user_id` (`user_id`,`clothing_id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_collectibles wordt geschreven
DROP TABLE IF EXISTS `users_collectibles`;
CREATE TABLE IF NOT EXISTS `users_collectibles` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_collectible_claims wordt geschreven
DROP TABLE IF EXISTS `users_collectible_claims`;
CREATE TABLE IF NOT EXISTS `users_collectible_claims` (
  `user_id` int(11) NOT NULL,
  `claim_key` varchar(96) NOT NULL,
  `claimed_amount` int(11) NOT NULL DEFAULT 0,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`claim_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_collectible_outfits wordt geschreven
DROP TABLE IF EXISTS `users_collectible_outfits`;
CREATE TABLE IF NOT EXISTS `users_collectible_outfits` (
  `user_id` int(11) NOT NULL,
  `asset_id` bigint(20) NOT NULL,
  `fallback_figure` varchar(255) NOT NULL DEFAULT '',
  `fallback_gender` char(1) NOT NULL DEFAULT 'M',
  `worn_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_collector_stats wordt geschreven
DROP TABLE IF EXISTS `users_collector_stats`;
CREATE TABLE IF NOT EXISTS `users_collector_stats` (
  `user_id` int(11) NOT NULL,
  `highest_score` int(11) NOT NULL DEFAULT 0,
  `mint_tokens` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_currency wordt geschreven
DROP TABLE IF EXISTS `users_currency`;
CREATE TABLE IF NOT EXISTS `users_currency` (
  `user_id` int(32) NOT NULL,
  `type` int(3) NOT NULL,
  `amount` int(64) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`type`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_custom_badge_settings wordt geschreven
DROP TABLE IF EXISTS `users_custom_badge_settings`;
CREATE TABLE IF NOT EXISTS `users_custom_badge_settings` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `badge_path` varchar(255) NOT NULL DEFAULT '/var/www/camwijs.eu/Gamedata/c_images/album1584',
  `badge_url` varchar(255) NOT NULL DEFAULT '/gamedata/c_images/album1584',
  `price_badge` int(11) NOT NULL DEFAULT 0,
  `currency_type` int(11) NOT NULL DEFAULT -1,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_daily_tasks wordt geschreven
DROP TABLE IF EXISTS `users_daily_tasks`;
CREATE TABLE IF NOT EXISTS `users_daily_tasks` (
  `user_id` int(11) NOT NULL,
  `task_id` int(11) NOT NULL,
  `task_day` date NOT NULL,
  `repeats` int(11) NOT NULL DEFAULT 0,
  `status` tinyint(4) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`task_id`,`task_day`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_discord_settings wordt geschreven
DROP TABLE IF EXISTS `users_discord_settings`;
CREATE TABLE IF NOT EXISTS `users_discord_settings` (
  `user_id` int(11) NOT NULL,
  `preference_version` int(11) NOT NULL DEFAULT 0,
  `show_habbo` enum('0','1') NOT NULL DEFAULT '1',
  `share_activity` enum('0','1') NOT NULL DEFAULT '1',
  `hide_in_hidden_rooms` enum('0','1') NOT NULL DEFAULT '1',
  `allow_joining` enum('0','1') NOT NULL DEFAULT '1',
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_earnings_claims wordt geschreven
DROP TABLE IF EXISTS `users_earnings_claims`;
CREATE TABLE IF NOT EXISTS `users_earnings_claims` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `category` varchar(64) NOT NULL,
  `period_key` varchar(32) NOT NULL,
  `claimed_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `users_earnings_claims_unique_period` (`user_id`,`category`,`period_key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_effects wordt geschreven
DROP TABLE IF EXISTS `users_effects`;
CREATE TABLE IF NOT EXISTS `users_effects` (
  `user_id` int(11) NOT NULL,
  `effect` int(5) NOT NULL,
  `duration` int(11) NOT NULL DEFAULT 86400,
  `activation_timestamp` int(11) NOT NULL DEFAULT -1,
  `total` int(2) NOT NULL DEFAULT 1,
  UNIQUE KEY `user_id` (`user_id`,`effect`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_favorite_rooms wordt geschreven
DROP TABLE IF EXISTS `users_favorite_rooms`;
CREATE TABLE IF NOT EXISTS `users_favorite_rooms` (
  `user_id` int(11) NOT NULL,
  `room_id` int(11) NOT NULL,
  UNIQUE KEY `user_id` (`user_id`,`room_id`) USING BTREE,
  KEY `fk_ufavrooms_room` (`room_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_first_login_setup wordt geschreven
DROP TABLE IF EXISTS `users_first_login_setup`;
CREATE TABLE IF NOT EXISTS `users_first_login_setup` (
  `user_id` int(11) NOT NULL,
  `completed` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_habbicons wordt geschreven
DROP TABLE IF EXISTS `users_habbicons`;
CREATE TABLE IF NOT EXISTS `users_habbicons` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_ignored wordt geschreven
DROP TABLE IF EXISTS `users_ignored`;
CREATE TABLE IF NOT EXISTS `users_ignored` (
  `user_id` int(11) NOT NULL,
  `target_id` int(11) NOT NULL,
  KEY `user_id` (`user_id`,`target_id`) USING BTREE,
  KEY `fk_uignored_target` (`target_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_marketplace_tokens wordt geschreven
DROP TABLE IF EXISTS `users_marketplace_tokens`;
CREATE TABLE IF NOT EXISTS `users_marketplace_tokens` (
  `user_id` int(11) NOT NULL,
  `tokens` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_navigator_settings wordt geschreven
DROP TABLE IF EXISTS `users_navigator_settings`;
CREATE TABLE IF NOT EXISTS `users_navigator_settings` (
  `user_id` int(11) NOT NULL,
  `caption` varchar(128) NOT NULL,
  `list_type` enum('list','thumbnails') NOT NULL DEFAULT 'list',
  `display` enum('visible','collapsed') NOT NULL DEFAULT 'visible',
  UNIQUE KEY `uq_users_navigator_settings_caption` (`user_id`,`caption`),
  KEY `user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_pets wordt geschreven
DROP TABLE IF EXISTS `users_pets`;
CREATE TABLE IF NOT EXISTS `users_pets` (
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
  `hunger` int(3) NOT NULL DEFAULT 0,
  `thirst` int(3) NOT NULL DEFAULT 0,
  `respect` int(11) NOT NULL DEFAULT 0,
  `created` int(11) NOT NULL,
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` double NOT NULL DEFAULT 0,
  `rot` int(11) NOT NULL DEFAULT 0,
  `hair_style` int(3) NOT NULL DEFAULT -1,
  `hair_color` int(3) NOT NULL DEFAULT 0,
  `saddle` enum('0','1') NOT NULL DEFAULT '0',
  `ride` enum('0','1') NOT NULL DEFAULT '0',
  `mp_type` int(3) NOT NULL DEFAULT 0,
  `mp_color` int(3) NOT NULL DEFAULT 0,
  `mp_nose` int(3) NOT NULL DEFAULT 0,
  `mp_nose_color` tinyint(2) NOT NULL DEFAULT 0,
  `mp_eyes` int(3) NOT NULL DEFAULT 0,
  `mp_eyes_color` tinyint(2) NOT NULL DEFAULT 0,
  `mp_mouth` int(3) NOT NULL DEFAULT 0,
  `mp_mouth_color` tinyint(2) NOT NULL DEFAULT 0,
  `mp_death_timestamp` int(11) NOT NULL DEFAULT 0,
  `mp_breedable` enum('0','1') NOT NULL DEFAULT '0',
  `mp_allow_breed` enum('0','1') NOT NULL DEFAULT '0',
  `gnome_data` varchar(80) NOT NULL DEFAULT '',
  `mp_is_dead` tinyint(1) NOT NULL DEFAULT 0,
  `saddle_item_id` int(11) DEFAULT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`,`room_id`),
  KEY `idx_users_pets_room_id` (`room_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=6546 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_profile_images wordt geschreven
DROP TABLE IF EXISTS `users_profile_images`;
CREATE TABLE IF NOT EXISTS `users_profile_images` (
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
) ENGINE=InnoDB AUTO_INCREMENT=3 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_quests wordt geschreven
DROP TABLE IF EXISTS `users_quests`;
CREATE TABLE IF NOT EXISTS `users_quests` (
  `user_id` int(11) NOT NULL,
  `quest_id` int(11) NOT NULL,
  `progress` int(11) NOT NULL DEFAULT 0,
  `accepted` tinyint(1) NOT NULL DEFAULT 0,
  `accepted_at` int(11) NOT NULL DEFAULT 0,
  `completed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`quest_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_recipes wordt geschreven
DROP TABLE IF EXISTS `users_recipes`;
CREATE TABLE IF NOT EXISTS `users_recipes` (
  `user_id` int(11) NOT NULL,
  `recipe` int(11) NOT NULL,
  UNIQUE KEY `user_id` (`user_id`,`recipe`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_remember_families wordt geschreven
DROP TABLE IF EXISTS `users_remember_families`;
CREATE TABLE IF NOT EXISTS `users_remember_families` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_reward_tracks wordt geschreven
DROP TABLE IF EXISTS `users_reward_tracks`;
CREATE TABLE IF NOT EXISTS `users_reward_tracks` (
  `user_id` int(11) NOT NULL,
  `track_id` varchar(64) NOT NULL,
  `points` int(11) NOT NULL DEFAULT 0,
  `premium` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`track_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_reward_track_prizes wordt geschreven
DROP TABLE IF EXISTS `users_reward_track_prizes`;
CREATE TABLE IF NOT EXISTS `users_reward_track_prizes` (
  `user_id` int(11) NOT NULL,
  `track_id` varchar(64) NOT NULL,
  `prize_id` varchar(64) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`track_id`,`prize_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_reward_track_tasks wordt geschreven
DROP TABLE IF EXISTS `users_reward_track_tasks`;
CREATE TABLE IF NOT EXISTS `users_reward_track_tasks` (
  `user_id` int(11) NOT NULL,
  `track_id` varchar(64) NOT NULL,
  `task_id` varchar(64) NOT NULL,
  `progress_count` int(11) NOT NULL DEFAULT 0,
  `peak_count` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`track_id`,`task_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_saved_searches wordt geschreven
DROP TABLE IF EXISTS `users_saved_searches`;
CREATE TABLE IF NOT EXISTS `users_saved_searches` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `search_code` varchar(255) NOT NULL,
  `filter` varchar(255) DEFAULT NULL,
  `user_id` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`),
  KEY `idx_users_saved_searches_user_id` (`user_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=30421 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_settings wordt geschreven
DROP TABLE IF EXISTS `users_settings`;
CREATE TABLE IF NOT EXISTS `users_settings` (
  `id` int(32) NOT NULL AUTO_INCREMENT,
  `user_id` int(32) NOT NULL DEFAULT 0 COMMENT 'WARNING: DONT HAVE YOUR CMS INSERT ANYTHING IN HERE. THE EMULATOR DOES THIS FOR YOU!',
  `credits` int(32) NOT NULL DEFAULT 0,
  `achievement_score` int(10) NOT NULL DEFAULT 0,
  `daily_respect_points` int(2) NOT NULL DEFAULT 3,
  `daily_pet_respect_points` int(2) NOT NULL DEFAULT 3,
  `respects_given` int(11) NOT NULL DEFAULT 0,
  `respects_received` int(11) NOT NULL DEFAULT 0,
  `safety_locked` enum('0','1') NOT NULL DEFAULT '0',
  `modtool_window_x` int(11) NOT NULL DEFAULT 0,
  `modtool_window_y` int(11) NOT NULL DEFAULT 0,
  `modtool_window_width` int(11) NOT NULL DEFAULT 0,
  `modtool_window_height` int(11) NOT NULL DEFAULT 0,
  `guild_id` int(16) NOT NULL DEFAULT 0,
  `can_change_name` enum('0','1') NOT NULL DEFAULT '0',
  `can_trade` enum('0','1') NOT NULL DEFAULT '1',
  `is_citizen` enum('0','1') NOT NULL DEFAULT '0',
  `citizen_level` int(2) NOT NULL DEFAULT 0,
  `helper_level` int(2) NOT NULL DEFAULT 0,
  `tradelock_amount` int(11) NOT NULL DEFAULT 0,
  `cfh_send` int(8) NOT NULL DEFAULT 0 COMMENT 'Amount of CFHs been send. Not include abusive.',
  `cfh_abusive` int(8) NOT NULL DEFAULT 0 COMMENT 'Amount of abusive CFHs have been send.',
  `cfh_warnings` int(8) NOT NULL DEFAULT 0 COMMENT 'Amount of warnings a user has received.',
  `cfh_bans` int(8) NOT NULL DEFAULT 0 COMMENT 'Amount of bans a user has received.',
  `block_following` enum('0','1') NOT NULL DEFAULT '0',
  `block_friendrequests` enum('0','1') NOT NULL DEFAULT '0',
  `hide_online` enum('0','1') NOT NULL DEFAULT '0',
  `hide_profile` enum('0','1') NOT NULL DEFAULT '0',
  `block_roominvites` enum('0','1') NOT NULL DEFAULT '0',
  `volume_system` int(3) NOT NULL DEFAULT 100,
  `volume_furni` int(3) NOT NULL DEFAULT 100,
  `volume_trax` int(3) NOT NULL DEFAULT 100,
  `old_chat` enum('0','1') NOT NULL DEFAULT '0',
  `block_camera_follow` enum('0','1') NOT NULL DEFAULT '0',
  `chat_color` int(2) NOT NULL DEFAULT 0,
  `home_room` int(32) NOT NULL DEFAULT 0,
  `online_time` int(32) NOT NULL DEFAULT 0 COMMENT 'Total online time in seconds.',
  `tags` varchar(255) NOT NULL DEFAULT 'Arcturus Emulator;',
  `club_expire_timestamp` int(11) NOT NULL DEFAULT 0,
  `login_streak` int(11) NOT NULL DEFAULT 0,
  `rent_space_id` int(32) NOT NULL DEFAULT 0,
  `rent_space_endtime` int(11) NOT NULL DEFAULT 0,
  `hof_points` int(16) NOT NULL DEFAULT 0,
  `block_alerts` enum('0','1') NOT NULL DEFAULT '0',
  `talent_track_citizenship_level` int(2) NOT NULL DEFAULT -1,
  `talent_track_helpers_level` int(2) NOT NULL DEFAULT -1,
  `ignore_bots` enum('0','1') NOT NULL DEFAULT '0',
  `ignore_pets` enum('0','1') NOT NULL DEFAULT '0',
  `nux` enum('0','1') NOT NULL DEFAULT '0',
  `mute_end_timestamp` int(11) NOT NULL DEFAULT 0,
  `allow_name_change` enum('0','1') NOT NULL DEFAULT '0',
  `perk_trade` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'Defines if a player has obtained the perk TRADE. When hotel.trading.requires.perk is set to 1, this perk is required in order to trade. Perk is obtained from the talen track.',
  `forums_post_count` int(11) DEFAULT 0,
  `ui_flags` int(11) NOT NULL DEFAULT 1,
  `has_gotten_default_saved_searches` tinyint(1) NOT NULL DEFAULT 0,
  `hc_gifts_claimed` int(10) DEFAULT 0,
  `last_hc_payday` int(10) DEFAULT 0,
  `max_rooms` int(10) DEFAULT 50,
  `max_friends` int(10) DEFAULT 300,
  `mentions_enabled` enum('0','1') NOT NULL DEFAULT '1',
  `mass_mentions_enabled` enum('0','1') NOT NULL DEFAULT '1',
  `builders_club_bonus_furni` int(11) NOT NULL DEFAULT 0,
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
  KEY `user_id` (`user_id`),
  KEY `achievement_score` (`achievement_score`)
) ENGINE=InnoDB AUTO_INCREMENT=10721 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_soundtracks wordt geschreven
DROP TABLE IF EXISTS `users_soundtracks`;
CREATE TABLE IF NOT EXISTS `users_soundtracks` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `soundtrack_id` int(11) NOT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  `updated_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `idx_users_soundtracks_soundtrack` (`soundtrack_id`),
  KEY `idx_users_soundtracks_user_id` (`user_id`,`id`)
) ENGINE=InnoDB AUTO_INCREMENT=9 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_special_item_claims wordt geschreven
DROP TABLE IF EXISTS `users_special_item_claims`;
CREATE TABLE IF NOT EXISTS `users_special_item_claims` (
  `user_id` int(11) NOT NULL,
  `claim_id` varchar(64) NOT NULL,
  `item_id` int(11) NOT NULL,
  `claimed_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`,`claim_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_subscriptions wordt geschreven
DROP TABLE IF EXISTS `users_subscriptions`;
CREATE TABLE IF NOT EXISTS `users_subscriptions` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) DEFAULT NULL,
  `subscription_type` varchar(255) DEFAULT NULL,
  `timestamp_start` int(10) unsigned DEFAULT NULL,
  `duration` int(10) unsigned DEFAULT NULL,
  `active` tinyint(1) DEFAULT 1,
  PRIMARY KEY (`id`),
  KEY `user_id` (`user_id`),
  KEY `subscription_type` (`subscription_type`),
  KEY `timestamp_start` (`timestamp_start`),
  KEY `active` (`active`)
) ENGINE=InnoDB AUTO_INCREMENT=1248 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_target_offer_purchases wordt geschreven
DROP TABLE IF EXISTS `users_target_offer_purchases`;
CREATE TABLE IF NOT EXISTS `users_target_offer_purchases` (
  `user_id` int(11) NOT NULL,
  `offer_id` int(11) NOT NULL,
  `state` int(11) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 0,
  `last_purchase` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `use_id` (`user_id`,`offer_id`) USING BTREE,
  KEY `idx_utop_offer_id` (`offer_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_wardrobe wordt geschreven
DROP TABLE IF EXISTS `users_wardrobe`;
CREATE TABLE IF NOT EXISTS `users_wardrobe` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL DEFAULT 0,
  `slot_id` int(11) NOT NULL DEFAULT 0,
  `look` varchar(256) NOT NULL,
  `gender` enum('M','F') NOT NULL DEFAULT 'F',
  PRIMARY KEY (`id`) USING BTREE,
  KEY `user_id` (`user_id`),
  KEY `idx_users_wardrobe_user_slot` (`user_id`,`slot_id`)
) ENGINE=InnoDB AUTO_INCREMENT=10640 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_wired_earnings wordt geschreven
DROP TABLE IF EXISTS `users_wired_earnings`;
CREATE TABLE IF NOT EXISTS `users_wired_earnings` (
  `user_id` int(11) NOT NULL,
  `category` varchar(32) NOT NULL,
  `credits` int(11) NOT NULL DEFAULT 0,
  `updated_at` timestamp NOT NULL DEFAULT current_timestamp() ON UPDATE current_timestamp(),
  PRIMARY KEY (`user_id`,`category`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.users_wordfilter wordt geschreven
DROP TABLE IF EXISTS `users_wordfilter`;
CREATE TABLE IF NOT EXISTS `users_wordfilter` (
  `user_id` int(11) NOT NULL,
  `word` varchar(64) NOT NULL,
  PRIMARY KEY (`user_id`,`word`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_cautions wordt geschreven
DROP TABLE IF EXISTS `user_cautions`;
CREATE TABLE IF NOT EXISTS `user_cautions` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_custom_badge wordt geschreven
DROP TABLE IF EXISTS `user_custom_badge`;
CREATE TABLE IF NOT EXISTS `user_custom_badge` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `badge_id` varchar(64) NOT NULL,
  `badge_name` varchar(64) NOT NULL DEFAULT '',
  `badge_description` varchar(255) NOT NULL DEFAULT '',
  `date_created` int(11) NOT NULL DEFAULT 0,
  `date_edit` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `badge_id` (`badge_id`),
  KEY `user_id` (`user_id`),
  CONSTRAINT `fk_user_custom_badge_user` FOREIGN KEY (`user_id`) REFERENCES `users` (`id`) ON DELETE CASCADE
) ENGINE=InnoDB AUTO_INCREMENT=22 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_home_items wordt geschreven
DROP TABLE IF EXISTS `user_home_items`;
CREATE TABLE IF NOT EXISTS `user_home_items` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `home_item_id` bigint(20) unsigned NOT NULL,
  `x` int(11) NOT NULL DEFAULT 0,
  `y` int(11) NOT NULL DEFAULT 0,
  `z` int(11) NOT NULL DEFAULT 0,
  `placed` tinyint(1) NOT NULL DEFAULT 0,
  `is_reversed` tinyint(1) NOT NULL DEFAULT 0,
  `extra_data` text DEFAULT NULL,
  `theme` varchar(15) DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `user_home_items_user` (`user_id`,`placed`),
  KEY `user_home_items_item` (`home_item_id`)
) ENGINE=InnoDB AUTO_INCREMENT=21 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_home_messages wordt geschreven
DROP TABLE IF EXISTS `user_home_messages`;
CREATE TABLE IF NOT EXISTS `user_home_messages` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `recipient_user_id` int(11) NOT NULL,
  `content` text NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `user_home_messages_recipient` (`recipient_user_id`,`created_at`),
  KEY `user_home_messages_user` (`user_id`,`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_home_ratings wordt geschreven
DROP TABLE IF EXISTS `user_home_ratings`;
CREATE TABLE IF NOT EXISTS `user_home_ratings` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `rated_user_id` int(11) NOT NULL,
  `rating` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `user_home_ratings_user_id_rated_user_id_unique` (`user_id`,`rated_user_id`),
  KEY `user_home_ratings_rated` (`rated_user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_nick_icons wordt geschreven
DROP TABLE IF EXISTS `user_nick_icons`;
CREATE TABLE IF NOT EXISTS `user_nick_icons` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `icon_key` varchar(50) NOT NULL,
  `active` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  UNIQUE KEY `uk_user_icon` (`user_id`,`icon_key`),
  KEY `idx_user_active` (`user_id`,`active`)
) ENGINE=InnoDB AUTO_INCREMENT=44 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_permission_overrides wordt geschreven
DROP TABLE IF EXISTS `user_permission_overrides`;
CREATE TABLE IF NOT EXISTS `user_permission_overrides` (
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
  UNIQUE KEY `user_key` (`user_id`,`permission_key`),
  KEY `expires_at` (`expires_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_prefixes wordt geschreven
DROP TABLE IF EXISTS `user_prefixes`;
CREATE TABLE IF NOT EXISTS `user_prefixes` (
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
) ENGINE=InnoDB AUTO_INCREMENT=61 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_referrals wordt geschreven
DROP TABLE IF EXISTS `user_referrals`;
CREATE TABLE IF NOT EXISTS `user_referrals` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `referrals_total` bigint(20) unsigned NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `user_referrals_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_temporary_ranks wordt geschreven
DROP TABLE IF EXISTS `user_temporary_ranks`;
CREATE TABLE IF NOT EXISTS `user_temporary_ranks` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_visual_settings wordt geschreven
DROP TABLE IF EXISTS `user_visual_settings`;
CREATE TABLE IF NOT EXISTS `user_visual_settings` (
  `user_id` int(11) NOT NULL,
  `display_order` varchar(50) NOT NULL DEFAULT 'icon-prefix-name',
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.user_window_settings wordt geschreven
DROP TABLE IF EXISTS `user_window_settings`;
CREATE TABLE IF NOT EXISTS `user_window_settings` (
  `user_id` int(11) NOT NULL,
  `x` int(16) NOT NULL DEFAULT 100,
  `y` int(16) NOT NULL DEFAULT 100,
  `width` int(16) NOT NULL DEFAULT 435,
  `height` int(16) NOT NULL DEFAULT 535,
  `open_searches` enum('0','1') NOT NULL DEFAULT '0',
  UNIQUE KEY `user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.vouchers wordt geschreven
DROP TABLE IF EXISTS `vouchers`;
CREATE TABLE IF NOT EXISTS `vouchers` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `code` varchar(10) NOT NULL,
  `credits` int(11) NOT NULL DEFAULT 0,
  `points` int(11) NOT NULL DEFAULT 0,
  `points_type` int(3) NOT NULL DEFAULT 0,
  `catalog_item_id` int(11) NOT NULL DEFAULT 0,
  `amount` int(11) NOT NULL DEFAULT 1,
  `limit` int(11) NOT NULL DEFAULT -1,
  PRIMARY KEY (`id`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.voucher_history wordt geschreven
DROP TABLE IF EXISTS `voucher_history`;
CREATE TABLE IF NOT EXISTS `voucher_history` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `voucher_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`) USING BTREE,
  KEY `idx_vh_voucher_id` (`voucher_id`),
  KEY `idx_vh_user_id` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_articles wordt geschreven
DROP TABLE IF EXISTS `website_articles`;
CREATE TABLE IF NOT EXISTS `website_articles` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `slug` varchar(255) NOT NULL,
  `title` varchar(255) NOT NULL,
  `short_story` varchar(255) NOT NULL,
  `full_story` longtext NOT NULL,
  `user_id` varchar(255) NOT NULL,
  `image` varchar(255) NOT NULL DEFAULT 'website_news_images/default.png',
  `can_comment` tinyint(1) NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `deleted_at` timestamp NULL DEFAULT NULL,
  `views` int(10) unsigned NOT NULL DEFAULT 0,
  `category_id` bigint(20) unsigned DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `slug` (`slug`),
  KEY `website_articles_category` (`category_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_article_comments wordt geschreven
DROP TABLE IF EXISTS `website_article_comments`;
CREATE TABLE IF NOT EXISTS `website_article_comments` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `article_id` bigint(20) unsigned NOT NULL,
  `user_id` int(11) NOT NULL,
  `comment` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `website_article_comments_article` (`article_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_article_reactions wordt geschreven
DROP TABLE IF EXISTS `website_article_reactions`;
CREATE TABLE IF NOT EXISTS `website_article_reactions` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(10) unsigned NOT NULL,
  `article_id` bigint(20) unsigned NOT NULL,
  `reaction` varchar(50) NOT NULL,
  `active` tinyint(1) NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `website_article_reactions_unique` (`article_id`,`user_id`,`reaction`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_beta_codes wordt geschreven
DROP TABLE IF EXISTS `website_beta_codes`;
CREATE TABLE IF NOT EXISTS `website_beta_codes` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `code` varchar(255) NOT NULL,
  `user_id` int(11) DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `code` (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_drawbadges wordt geschreven
DROP TABLE IF EXISTS `website_drawbadges`;
CREATE TABLE IF NOT EXISTS `website_drawbadges` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `badge_path` varchar(255) NOT NULL,
  `badge_url` varchar(255) NOT NULL,
  `badge_name` varchar(255) NOT NULL,
  `badge_desc` varchar(255) NOT NULL,
  `published` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `website_drawbadges_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_help_center_categories wordt geschreven
DROP TABLE IF EXISTS `website_help_center_categories`;
CREATE TABLE IF NOT EXISTS `website_help_center_categories` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `content` text NOT NULL,
  `position` int(10) unsigned NOT NULL DEFAULT 1,
  `image_url` varchar(255) DEFAULT NULL,
  `button_text` varchar(255) DEFAULT NULL,
  `button_url` varchar(255) DEFAULT NULL,
  `button_color` varchar(16) NOT NULL DEFAULT '#eeb425',
  `button_border_color` varchar(16) NOT NULL DEFAULT '#facc15',
  `small_box` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_help_center_tickets wordt geschreven
DROP TABLE IF EXISTS `website_help_center_tickets`;
CREATE TABLE IF NOT EXISTS `website_help_center_tickets` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) DEFAULT NULL,
  `category_id` bigint(20) unsigned DEFAULT NULL,
  `title` varchar(255) NOT NULL,
  `content` text NOT NULL,
  `open` tinyint(1) NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `website_help_center_tickets_user` (`user_id`),
  KEY `website_help_center_tickets_open` (`open`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_help_center_ticket_replies wordt geschreven
DROP TABLE IF EXISTS `website_help_center_ticket_replies`;
CREATE TABLE IF NOT EXISTS `website_help_center_ticket_replies` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `ticket_id` bigint(20) unsigned NOT NULL,
  `user_id` int(11) NOT NULL,
  `content` text NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `website_help_center_ticket_replies_ticket` (`ticket_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_maintenance_tasks wordt geschreven
DROP TABLE IF EXISTS `website_maintenance_tasks`;
CREATE TABLE IF NOT EXISTS `website_maintenance_tasks` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) DEFAULT NULL,
  `task` varchar(255) NOT NULL,
  `completed` tinyint(1) NOT NULL DEFAULT 0,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_open_positions wordt geschreven
DROP TABLE IF EXISTS `website_open_positions`;
CREATE TABLE IF NOT EXISTS `website_open_positions` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `position_kind` varchar(255) NOT NULL DEFAULT 'rank',
  `permission_id` int(11) DEFAULT NULL,
  `team_id` bigint(20) unsigned DEFAULT NULL,
  `description` varchar(255) NOT NULL,
  `apply_from` timestamp NULL DEFAULT NULL,
  `apply_to` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_password_resets wordt geschreven
DROP TABLE IF EXISTS `website_password_resets`;
CREATE TABLE IF NOT EXISTS `website_password_resets` (
  `email` varchar(255) NOT NULL,
  `token` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`token`),
  KEY `website_password_resets_email` (`email`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_paypal_transactions wordt geschreven
DROP TABLE IF EXISTS `website_paypal_transactions`;
CREATE TABLE IF NOT EXISTS `website_paypal_transactions` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `transaction_id` varchar(255) NOT NULL,
  `status` varchar(255) DEFAULT NULL,
  `description` varchar(512) DEFAULT NULL,
  `amount` int(11) NOT NULL,
  `currency` varchar(255) NOT NULL DEFAULT 'EUR',
  `capture_id` varchar(255) DEFAULT NULL,
  `credited_at` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `website_paypal_transactions_transaction_id_unique` (`transaction_id`),
  UNIQUE KEY `website_paypal_transactions_capture_id_unique` (`capture_id`),
  KEY `website_paypal_transactions_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_permissions wordt geschreven
DROP TABLE IF EXISTS `website_permissions`;
CREATE TABLE IF NOT EXISTS `website_permissions` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `permission` varchar(255) NOT NULL,
  `min_rank` varchar(255) DEFAULT NULL,
  `description` varchar(255) DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `permission` (`permission`)
) ENGINE=InnoDB AUTO_INCREMENT=30 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_photo_likes wordt geschreven
DROP TABLE IF EXISTS `website_photo_likes`;
CREATE TABLE IF NOT EXISTS `website_photo_likes` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `photo_id` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `photo_likes_once` (`photo_id`,`user_id`),
  KEY `photo_likes_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_player_payments wordt geschreven
DROP TABLE IF EXISTS `website_player_payments`;
CREATE TABLE IF NOT EXISTS `website_player_payments` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `sender_id` int(11) DEFAULT NULL,
  `sender_username` varchar(50) NOT NULL,
  `recipient_id` int(11) DEFAULT NULL,
  `recipient_username` varchar(50) NOT NULL,
  `currency` varchar(20) NOT NULL,
  `currency_type` int(11) NOT NULL,
  `amount` int(10) unsigned NOT NULL,
  `status` varchar(10) NOT NULL,
  `note` varchar(255) DEFAULT NULL,
  `ip_address` varchar(45) DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  KEY `website_player_payments_sender` (`sender_id`,`currency`,`created_at`),
  KEY `website_player_payments_status` (`status`,`created_at`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_rare_values wordt geschreven
DROP TABLE IF EXISTS `website_rare_values`;
CREATE TABLE IF NOT EXISTS `website_rare_values` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `category_id` bigint(20) unsigned NOT NULL,
  `item_id` int(11) DEFAULT NULL,
  `name` varchar(255) NOT NULL,
  `credit_value` varchar(255) DEFAULT NULL,
  `currency_value` varchar(255) DEFAULT NULL,
  `currency_type` varchar(255) NOT NULL DEFAULT 'diamonds',
  `furniture_icon` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `website_rare_values_item` (`item_id`),
  KEY `website_rare_values_name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_rare_value_categories wordt geschreven
DROP TABLE IF EXISTS `website_rare_value_categories`;
CREATE TABLE IF NOT EXISTS `website_rare_value_categories` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `badge` varchar(255) NOT NULL,
  `priority` int(10) unsigned NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_rules wordt geschreven
DROP TABLE IF EXISTS `website_rules`;
CREATE TABLE IF NOT EXISTS `website_rules` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `category_id` bigint(20) unsigned DEFAULT NULL,
  `paragraph` varchar(8) NOT NULL,
  `rule` text NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_rule_categories wordt geschreven
DROP TABLE IF EXISTS `website_rule_categories`;
CREATE TABLE IF NOT EXISTS `website_rule_categories` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `description` varchar(255) NOT NULL,
  `badge` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `name` (`name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_settings wordt geschreven
DROP TABLE IF EXISTS `website_settings`;
CREATE TABLE IF NOT EXISTS `website_settings` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `key` varchar(255) NOT NULL,
  `value` text DEFAULT NULL,
  `comment` varchar(255) NOT NULL DEFAULT '',
  PRIMARY KEY (`id`),
  UNIQUE KEY `key` (`key`)
) ENGINE=InnoDB AUTO_INCREMENT=65 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_shop_categories wordt geschreven
DROP TABLE IF EXISTS `website_shop_categories`;
CREATE TABLE IF NOT EXISTS `website_shop_categories` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `slug` varchar(255) NOT NULL,
  `icon` varchar(255) DEFAULT NULL,
  `sort_order` int(10) unsigned NOT NULL DEFAULT 0,
  `is_active` tinyint(1) NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `slug` (`slug`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_shop_items wordt geschreven
DROP TABLE IF EXISTS `website_shop_items`;
CREATE TABLE IF NOT EXISTS `website_shop_items` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `name` varchar(255) NOT NULL,
  `image` varchar(255) DEFAULT NULL,
  `type` varchar(255) NOT NULL,
  `type_value` varchar(255) NOT NULL,
  `is_active` tinyint(1) NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_shop_packages wordt geschreven
DROP TABLE IF EXISTS `website_shop_packages`;
CREATE TABLE IF NOT EXISTS `website_shop_packages` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `website_shop_category_id` bigint(20) unsigned DEFAULT NULL,
  `sort_order` int(10) unsigned NOT NULL DEFAULT 0,
  `name` varchar(255) NOT NULL,
  `description` text DEFAULT NULL,
  `image` varchar(255) DEFAULT NULL,
  `price` int(10) unsigned NOT NULL,
  `min_rank` int(10) unsigned DEFAULT NULL,
  `max_rank` int(10) unsigned DEFAULT NULL,
  `limit_per_user` int(10) unsigned DEFAULT NULL,
  `stock` int(10) unsigned DEFAULT NULL,
  `is_giftable` tinyint(1) NOT NULL DEFAULT 1,
  `available_from` timestamp NULL DEFAULT NULL,
  `available_to` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_shop_package_items wordt geschreven
DROP TABLE IF EXISTS `website_shop_package_items`;
CREATE TABLE IF NOT EXISTS `website_shop_package_items` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `website_shop_package_id` bigint(20) unsigned NOT NULL,
  `website_shop_item_id` bigint(20) unsigned NOT NULL,
  `quantity` int(10) unsigned NOT NULL DEFAULT 1,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `package_item_unique` (`website_shop_package_id`,`website_shop_item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_shop_purchases wordt geschreven
DROP TABLE IF EXISTS `website_shop_purchases`;
CREATE TABLE IF NOT EXISTS `website_shop_purchases` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `website_shop_package_id` bigint(20) unsigned NOT NULL,
  `gifted_to` int(11) DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  KEY `website_shop_purchases_user` (`user_id`,`website_shop_package_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_shop_vouchers wordt geschreven
DROP TABLE IF EXISTS `website_shop_vouchers`;
CREATE TABLE IF NOT EXISTS `website_shop_vouchers` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `code` varchar(255) NOT NULL,
  `max_uses` int(10) unsigned NOT NULL DEFAULT 1,
  `use_count` int(10) unsigned NOT NULL DEFAULT 0,
  `amount` bigint(20) unsigned NOT NULL,
  `expires_at` timestamp NULL DEFAULT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `code` (`code`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_social_logins wordt geschreven
DROP TABLE IF EXISTS `website_social_logins`;
CREATE TABLE IF NOT EXISTS `website_social_logins` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `provider` varchar(16) NOT NULL,
  `subject` varchar(255) NOT NULL,
  `email` varchar(255) DEFAULT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  `last_used_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `social_logins_subject` (`provider`,`subject`),
  UNIQUE KEY `social_logins_user` (`user_id`,`provider`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_staff_applications wordt geschreven
DROP TABLE IF EXISTS `website_staff_applications`;
CREATE TABLE IF NOT EXISTS `website_staff_applications` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `application_key` varchar(255) DEFAULT NULL,
  `user_id` int(11) NOT NULL,
  `rank_id` int(11) DEFAULT NULL,
  `team_id` bigint(20) unsigned DEFAULT NULL,
  `content` text NOT NULL,
  `status` varchar(20) NOT NULL DEFAULT 'pending',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `approved_by` int(11) DEFAULT NULL,
  `approved_at` timestamp NULL DEFAULT NULL,
  `rejected_by` int(11) DEFAULT NULL,
  `rejected_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `staff_applications_key_unique` (`application_key`),
  KEY `website_staff_applications_user` (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_teams wordt geschreven
DROP TABLE IF EXISTS `website_teams`;
CREATE TABLE IF NOT EXISTS `website_teams` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `rank_name` varchar(255) NOT NULL,
  `hidden_rank` tinyint(1) NOT NULL DEFAULT 0,
  `badge` varchar(255) DEFAULT NULL,
  `job_description` varchar(255) DEFAULT NULL,
  `staff_color` varchar(255) NOT NULL DEFAULT '#327fa8',
  `staff_background` varchar(255) NOT NULL DEFAULT 'staff-bg.png',
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `rank_name` (`rank_name`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_used_shop_vouchers wordt geschreven
DROP TABLE IF EXISTS `website_used_shop_vouchers`;
CREATE TABLE IF NOT EXISTS `website_used_shop_vouchers` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `voucher_id` bigint(20) unsigned NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  `ip_address` varchar(64) DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `website_used_shop_vouchers_unique` (`user_id`,`voucher_id`),
  KEY `website_used_shop_vouchers_address` (`voucher_id`,`ip_address`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_user_tags wordt geschreven
DROP TABLE IF EXISTS `website_user_tags`;
CREATE TABLE IF NOT EXISTS `website_user_tags` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `tag` varchar(25) NOT NULL,
  `created_at` timestamp NOT NULL DEFAULT current_timestamp(),
  PRIMARY KEY (`id`),
  UNIQUE KEY `website_user_tags_unique` (`user_id`,`tag`),
  KEY `website_user_tags_tag` (`tag`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.website_wordfilter wordt geschreven
DROP TABLE IF EXISTS `website_wordfilter`;
CREATE TABLE IF NOT EXISTS `website_wordfilter` (
  `id` bigint(20) unsigned NOT NULL AUTO_INCREMENT,
  `word` varchar(255) NOT NULL,
  `created_at` timestamp NULL DEFAULT NULL,
  `updated_at` timestamp NULL DEFAULT NULL,
  PRIMARY KEY (`id`),
  UNIQUE KEY `word` (`word`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wheel_prizes wordt geschreven
DROP TABLE IF EXISTS `wheel_prizes`;
CREATE TABLE IF NOT EXISTS `wheel_prizes` (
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
) ENGINE=InnoDB AUTO_INCREMENT=9 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wheel_recent_wins wordt geschreven
DROP TABLE IF EXISTS `wheel_recent_wins`;
CREATE TABLE IF NOT EXISTS `wheel_recent_wins` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `user_id` int(11) NOT NULL,
  `username` varchar(64) NOT NULL DEFAULT '',
  `look` varchar(255) NOT NULL DEFAULT '',
  `prize_label` varchar(64) NOT NULL DEFAULT '',
  `won_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_wheel_recent_wins_id` (`id`)
) ENGINE=InnoDB AUTO_INCREMENT=773 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wheel_user_state wordt geschreven
DROP TABLE IF EXISTS `wheel_user_state`;
CREATE TABLE IF NOT EXISTS `wheel_user_state` (
  `user_id` int(11) NOT NULL,
  `free_spins` int(11) NOT NULL DEFAULT 0,
  `extra_spins` int(11) NOT NULL DEFAULT 0,
  `last_reset` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`user_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_uca1400_ai_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_chests wordt geschreven
DROP TABLE IF EXISTS `wired_chests`;
CREATE TABLE IF NOT EXISTS `wired_chests` (
  `item_id` int(11) NOT NULL,
  `owner_id` int(11) NOT NULL DEFAULT 0,
  `kind` tinyint(4) NOT NULL DEFAULT 0,
  `coins` int(11) NOT NULL DEFAULT 0,
  `capacity_level` int(11) NOT NULL DEFAULT 0,
  `settings` text NOT NULL,
  PRIMARY KEY (`item_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_chest_items wordt geschreven
DROP TABLE IF EXISTS `wired_chest_items`;
CREATE TABLE IF NOT EXISTS `wired_chest_items` (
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

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_chest_transactions wordt geschreven
DROP TABLE IF EXISTS `wired_chest_transactions`;
CREATE TABLE IF NOT EXISTS `wired_chest_transactions` (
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
) ENGINE=InnoDB AUTO_INCREMENT=21 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_emulator_settings wordt geschreven
DROP TABLE IF EXISTS `wired_emulator_settings`;
CREATE TABLE IF NOT EXISTS `wired_emulator_settings` (
  `key` varchar(191) NOT NULL,
  `value` mediumtext NOT NULL,
  `comment` mediumtext NOT NULL,
  PRIMARY KEY (`key`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_link_endpoints wordt geschreven
DROP TABLE IF EXISTS `wired_link_endpoints`;
CREATE TABLE IF NOT EXISTS `wired_link_endpoints` (
  `item_id` int(11) NOT NULL,
  `network_id` int(10) unsigned DEFAULT NULL,
  `room_id` int(11) NOT NULL,
  `owner_id` int(11) NOT NULL,
  `receive_local` tinyint(1) NOT NULL DEFAULT 0,
  PRIMARY KEY (`item_id`),
  UNIQUE KEY `uniq_wired_link_endpoints_network_room` (`network_id`,`room_id`),
  KEY `idx_wired_link_endpoints_owner` (`owner_id`)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_link_networks wordt geschreven
DROP TABLE IF EXISTS `wired_link_networks`;
CREATE TABLE IF NOT EXISTS `wired_link_networks` (
  `id` int(10) unsigned NOT NULL AUTO_INCREMENT,
  `owner_id` int(11) NOT NULL,
  `name` varchar(255) NOT NULL,
  `created_at` int(11) NOT NULL DEFAULT 0,
  PRIMARY KEY (`id`),
  KEY `idx_wired_link_networks_owner` (`owner_id`)
) ENGINE=InnoDB AUTO_INCREMENT=2 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wired_rewards_given wordt geschreven
DROP TABLE IF EXISTS `wired_rewards_given`;
CREATE TABLE IF NOT EXISTS `wired_rewards_given` (
  `id` int(11) NOT NULL AUTO_INCREMENT,
  `wired_item` int(11) NOT NULL,
  `user_id` int(11) NOT NULL,
  `reward_id` int(11) NOT NULL,
  `timestamp` int(11) NOT NULL,
  PRIMARY KEY (`id`),
  KEY `idx_wired_rewards_item_user_time` (`wired_item`,`user_id`,`timestamp`)
) ENGINE=InnoDB AUTO_INCREMENT=44 DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_general_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.wordfilter wordt geschreven
DROP TABLE IF EXISTS `wordfilter`;
CREATE TABLE IF NOT EXISTS `wordfilter` (
  `key` varchar(256) NOT NULL COMMENT 'The word to filter.',
  `replacement` varchar(16) NOT NULL COMMENT 'What the word should be replaced with.',
  `hide` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'Wether the whole message that contains this word should be hidden from being displayed.',
  `report` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'Wether the message should be reported as auto-report to the moderators.',
  `mute` int(3) NOT NULL DEFAULT 0 COMMENT 'Time user gets muted for mentioning this word.',
  `prefix_only` enum('0','1') NOT NULL DEFAULT '0' COMMENT 'When 1, this word only applies to custom prefixes, not to chat/motto/guild.',
  UNIQUE KEY `key` (`key`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  tabel develop.youtube_playlists wordt geschreven
DROP TABLE IF EXISTS `youtube_playlists`;
CREATE TABLE IF NOT EXISTS `youtube_playlists` (
  `item_id` int(11) NOT NULL,
  `playlist_id` varchar(255) NOT NULL COMMENT 'YouTube playlist ID',
  `order` int(11) NOT NULL DEFAULT 0,
  UNIQUE KEY `item_id` (`item_id`,`playlist_id`,`order`) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci ROW_FORMAT=DYNAMIC;

-- Data exporteren was gedeselecteerd

-- Structuur van  trigger develop.logs_economy_immutable_delete wordt geschreven
DROP TRIGGER IF EXISTS `logs_economy_immutable_delete`;
SET @OLDTMP_SQL_MODE=@@SQL_MODE, SQL_MODE='IGNORE_SPACE,STRICT_TRANS_TABLES,ERROR_FOR_DIVISION_BY_ZERO,NO_AUTO_CREATE_USER,NO_ENGINE_SUBSTITUTION';
DELIMITER //
CREATE TRIGGER `logs_economy_immutable_delete`
    BEFORE DELETE ON `logs_economy`
    FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'logs_economy is append-only'//
DELIMITER ;
SET SQL_MODE=@OLDTMP_SQL_MODE;

-- Structuur van  trigger develop.logs_economy_immutable_update wordt geschreven
DROP TRIGGER IF EXISTS `logs_economy_immutable_update`;
SET @OLDTMP_SQL_MODE=@@SQL_MODE, SQL_MODE='IGNORE_SPACE,STRICT_TRANS_TABLES,ERROR_FOR_DIVISION_BY_ZERO,NO_AUTO_CREATE_USER,NO_ENGINE_SUBSTITUTION';
DELIMITER //
CREATE TRIGGER `logs_economy_immutable_update`
    BEFORE UPDATE ON `logs_economy`
    FOR EACH ROW
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'logs_economy is append-only'//
DELIMITER ;
SET SQL_MODE=@OLDTMP_SQL_MODE;

/*!40103 SET TIME_ZONE=IFNULL(@OLD_TIME_ZONE, 'system') */;
/*!40101 SET SQL_MODE=IFNULL(@OLD_SQL_MODE, '') */;
/*!40014 SET FOREIGN_KEY_CHECKS=IFNULL(@OLD_FOREIGN_KEY_CHECKS, 1) */;
/*!40101 SET CHARACTER_SET_CLIENT=@OLD_CHARACTER_SET_CLIENT */;
/*!40111 SET SQL_NOTES=IFNULL(@OLD_SQL_NOTES, 1) */;
