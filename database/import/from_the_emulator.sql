-- Fills the empty tables of a new hotel with what the emulator's database has.
--
-- Run it in the new database, once its tables are there. The old one is called `emulator` here; put its
-- own name in that place:
--
--     sed 's/\bemulator\b/its_name/g' from_the_emulator.sql | mariadb new_hotel
--
-- Nothing in the old database is changed. Rows about somebody or something that is not there any more
-- stay behind, and the counts at the end say how many of each did. It is all or nothing: if anything goes
-- wrong, the new tables are as empty as before.

SET NAMES utf8mb4;
SET SESSION sql_mode = 'STRICT_ALL_TABLES,NO_ENGINE_SUBSTITUTION,NO_AUTO_VALUE_ON_ZERO';
START TRANSACTION;

-- The hotel, and who may do what in it.

INSERT INTO settings (name, value, meaning)
SELECT `key`, value, LEFT(COALESCE(comment, ''), 1024) FROM `emulator`.emulator_settings;

INSERT INTO texts (name, value)
SELECT `key`, value FROM `emulator`.emulator_texts;

INSERT INTO ranks (id, name, level, badge, prefix, prefix_colour, logs_commands)
SELECT id, rank_name, level, badge, prefix, prefix_color, log_commands = '1'
FROM `emulator`.permission_ranks;

INSERT INTO permissions (name, meaning)
SELECT permission_key, LEFT(comment, 1024) FROM `emulator`.permission_definitions;

-- The old table has a column for each rank, and a hotel may have added some.
SET @every_rank = (
    SELECT CONCAT('INSERT INTO rank_permissions (rank_id, permission, extent) ', GROUP_CONCAT(
        'SELECT ', r.id, ', permission_key, IF(rank_', r.id, ' = 2, ''own_rooms'', ''everywhere'') ',
        'FROM `emulator`.permission_definitions WHERE rank_', r.id, ' IN (1, 2)' SEPARATOR ' UNION ALL '))
    FROM ranks r JOIN information_schema.columns c ON c.table_schema = 'emulator'
        AND c.table_name = 'permission_definitions' AND c.column_name = CONCAT('rank_', r.id));
EXECUTE IMMEDIATE @every_rank;

INSERT INTO rank_effects (effect, rank_id)
SELECT e.effect_id, e.min_rank FROM `emulator`.special_enables e JOIN ranks r ON r.id = e.min_rank;

-- People. Whoever has never been in the hotel has no settings yet, and gets the usual ones.

INSERT INTO users (id, name, rank_id, figure, gender, motto, joined_at, last_seen_at)
SELECT u.id, u.username, u.`rank`, u.look, IF(u.gender = 'F', 'female', 'male'), u.motto,
    '1970-01-01' + INTERVAL u.account_created SECOND, '1970-01-01' + INTERVAL NULLIF(u.last_online, 0) SECOND
FROM `emulator`.users u JOIN ranks r ON r.id = u.`rank`;

-- Tickets are good for one visit, so none come along.
INSERT INTO user_logins (user_id, password, email, is_email_verified, registered_address,
    last_address, last_machine, last_login_at)
SELECT u.id, o.password, NULLIF(LEFT(o.mail, 255), ''), o.mail_verified = '1', o.ip_register,
    o.ip_current, o.machine_id,
    '1970-01-01' + INTERVAL NULLIF(o.last_login, 0) SECOND
FROM users u JOIN `emulator`.users o ON o.id = u.id;

INSERT INTO user_restrictions (user_id, may_change_name, may_trade, has_earned_trading, is_safety_locked,
    muted_until)
SELECT u.id, COALESCE(s.allow_name_change = '1', FALSE), COALESCE(s.can_trade = '1', TRUE),
    COALESCE(s.perk_trade = '1', FALSE), COALESCE(s.safety_locked = '1', FALSE),
    '1970-01-01' + INTERVAL NULLIF(s.mute_end_timestamp, 0) SECOND
FROM users u LEFT JOIN `emulator`.users_settings s ON s.user_id = u.id;

INSERT INTO user_scores (user_id, achievements, respects_received, respects_left, pet_respects_left,
    respect_refills_left)
SELECT u.id, COALESCE(s.achievement_score, 0), COALESCE(s.respects_received, 0),
    COALESCE(s.daily_respect_points, 3), COALESCE(s.daily_pet_respect_points, 3),
    COALESCE(s.daily_respect_replenishes, 0)
FROM users u LEFT JOIN `emulator`.users_settings s ON s.user_id = u.id;

INSERT INTO user_preferences (user_id) SELECT id FROM users;

UPDATE user_preferences p JOIN `emulator`.users_settings s ON s.user_id = p.user_id SET
    p.volume_system = LEAST(GREATEST(s.volume_system, 0), 100),
    p.volume_furniture = LEAST(GREATEST(s.volume_furni, 0), 100),
    p.volume_music = LEAST(GREATEST(s.volume_trax, 0), 100),
    p.volume_soundboard = LEAST(GREATEST(s.volume_soundboard, 0), 100),
    p.volume_wired = LEAST(GREATEST(s.volume_wired, 0), 100),
    p.hides_online = s.hide_online = '1',
    p.hides_profile = s.hide_profile = '1',
    p.blocks_following = s.block_following = '1',
    p.blocks_friend_requests = s.block_friendrequests = '1',
    p.blocks_room_invites = s.block_roominvites = '1',
    p.blocks_alerts = s.block_alerts = '1',
    p.ignores_bots = s.ignore_bots = '1',
    p.ignores_pets = s.ignore_pets = '1',
    p.ignores_wired = s.wired_whisper_disabled = '1',
    p.online_notices = s.online_indicator_preference,
    p.chat_bubble = s.chat_color,
    p.chat_mode = s.chat_mode,
    p.chat_width = s.chat_bubble_width,
    p.chat_speed = s.chat_scroll_speed,
    p.chat_text_size = IF(s.chat_font_size BETWEEN 0 AND 4, s.chat_font_size, NULL),
    p.has_old_chat = s.old_chat = '1',
    p.has_still_camera = s.block_camera_follow = '1',
    p.has_seen_tour = s.nux = '1',
    p.ui_flags = s.ui_flags,
    p.wired_menu = s.wired_menu_preferences;

INSERT INTO user_subscriptions (id, user_id, kind, starts_at, ends_at, is_active)
SELECT s.id, u.id, s.subscription_type, '1970-01-01' + INTERVAL s.timestamp_start SECOND,
    '1970-01-01' + INTERVAL (s.timestamp_start + s.duration) SECOND, COALESCE(s.active, 0) = 1
FROM `emulator`.users_subscriptions s JOIN users u ON u.id = s.user_id
WHERE s.subscription_type IS NOT NULL AND s.timestamp_start IS NOT NULL AND s.duration IS NOT NULL;

-- Of several that are worn at once, the oldest stays on.
INSERT INTO user_icons (user_id, icon, is_worn)
SELECT u.id, i.icon_key, IF(i.id = worn.id, TRUE, NULL)
FROM `emulator`.user_nick_icons i JOIN users u ON u.id = i.user_id
LEFT JOIN (SELECT user_id, MIN(id) AS id FROM `emulator`.user_nick_icons WHERE active = 1 GROUP BY user_id) worn
    ON worn.user_id = i.user_id;

INSERT INTO user_prefixes (id, user_id, title, text, colour, icon, effect, font, is_own, is_worn)
SELECT p.id, u.id, p.display_name, p.text, p.color, p.icon, p.effect, p.font, p.is_custom = 1,
    IF(p.id = worn.id, TRUE, NULL)
FROM `emulator`.user_prefixes p JOIN users u ON u.id = p.user_id
LEFT JOIN (SELECT user_id, MIN(id) AS id FROM `emulator`.user_prefixes WHERE active = 1 GROUP BY user_id) worn
    ON worn.user_id = p.user_id;

-- A friendship may have been written down for one of the two alone.
INSERT INTO user_friends (user_id, friend_id, relation, since)
SELECT u.id, f.id, o.relation, '1970-01-01' + INTERVAL o.friends_since SECOND
FROM `emulator`.messenger_friendships o
JOIN users u ON u.id = o.user_one_id JOIN users f ON f.id = o.user_two_id
WHERE u.id <> f.id;
INSERT IGNORE INTO user_friends (user_id, friend_id, since) SELECT friend_id, user_id, since FROM user_friends;

INSERT INTO user_ignores (user_id, ignored_id)
SELECT DISTINCT u.id, t.id FROM `emulator`.users_ignored i
JOIN users u ON u.id = i.user_id JOIN users t ON t.id = i.target_id;

INSERT INTO user_blocks (user_id, blocked_id)
SELECT u.id, t.id FROM `emulator`.users_blocked b
JOIN users u ON u.id = b.user_id JOIN users t ON t.id = b.target_id;

-- Rooms.

INSERT INTO room_models (name, door_x, door_y, door_facing, squares, is_club_only)
SELECT name, door_x, door_y, door_dir, heightmap, club_only = '1' FROM `emulator`.room_models;

INSERT INTO rooms (id, owner_id, name, description, model, access, password, category, max_users, score,
    is_public, is_staff_pick, created_at)
SELECT r.id, u.id, r.name, r.description, m.name,
    CASE r.state WHEN 'locked' THEN 'doorbell' WHEN 'friends_only' THEN 'friends' ELSE r.state END,
    NULLIF(r.password, ''), r.category, r.users_max, r.score, r.is_public = '1', r.is_staff_picked = '1',
    '1970-01-01' + INTERVAL NULLIF(r.date_created, 0) SECOND
FROM `emulator`.rooms r JOIN users u ON u.id = r.owner_id JOIN room_models m ON m.name = r.model;

INSERT INTO room_plans (room_id, door_x, door_y, door_facing, squares)
SELECT r.id, c.door_x, c.door_y, c.door_dir, c.heightmap
FROM `emulator`.room_models_custom c JOIN rooms r ON r.id = c.id
JOIN `emulator`.rooms o ON o.id = r.id AND o.override_model = '1';

INSERT INTO room_looks (room_id, wallpaper, flooring, landscape, wall_thickness, floor_thickness,
    wall_height, hides_walls)
SELECT r.id, NULLIF(o.paper_wall, '0.0'), NULLIF(o.paper_floor, '0.0'), NULLIF(o.paper_landscape, '0.0'),
    o.thickness_wall, o.thickness_floor, NULLIF(o.wall_height, -1), o.allow_hidewall = '1'
FROM rooms r JOIN `emulator`.rooms o ON o.id = r.id;

INSERT INTO room_rules (room_id, trade_mode, who_mutes, who_kicks, who_bans, allows_pets,
    allows_pets_to_eat, silences_pets, allows_walkthrough, allows_diagonals, allows_underpass,
    leaves_by_door, sleeps_after, leaves_after)
SELECT r.id, o.trade_mode, o.who_can_mute, o.who_can_kick, o.who_can_ban, o.allow_other_pets = '1',
    o.allow_other_pets_eat = '1', o.mute_all_pets, o.allow_walkthrough = '1', o.move_diagonally = '1',
    o.allow_underpass = '1', o.leave_on_door_tile,
    IF(o.idle_sleep_enabled, o.idle_sleep_timeout_seconds, NULL),
    IF(o.idle_autokick_enabled, o.idle_autokick_timeout_seconds, NULL)
FROM rooms r JOIN `emulator`.rooms o ON o.id = r.id;

INSERT INTO room_chat (room_id, mode, weight, speed, distance, protection)
SELECT r.id, o.chat_mode, o.chat_weight, o.chat_speed, o.chat_hearing_distance, o.chat_protection
FROM rooms r JOIN `emulator`.rooms o ON o.id = r.id;

INSERT INTO room_wired (room_id, who_looks, who_sets, timezone)
SELECT r.id, w.inspect_mask, w.modify_mask, w.timezone
FROM `emulator`.room_wired_settings w JOIN rooms r ON r.id = w.room_id;

INSERT INTO room_tags (room_id, position, tag)
SELECT r.id, t.position, LEFT(t.tag, 100) FROM rooms r JOIN `emulator`.rooms o ON o.id = r.id
JOIN JSON_TABLE(CONCAT('[', REPLACE(JSON_QUOTE(o.tags), ';', '","'), ']'), '$[*]'
    COLUMNS (position FOR ORDINALITY, tag VARCHAR(500) PATH '$')) t
WHERE t.tag <> '';

INSERT INTO room_rights (room_id, user_id)
SELECT DISTINCT r.id, u.id FROM `emulator`.room_rights o
JOIN rooms r ON r.id = o.room_id JOIN users u ON u.id = o.user_id;

INSERT INTO room_bans (room_id, user_id, ends_at)
SELECT r.id, u.id, '1970-01-01' + INTERVAL MAX(o.ends) SECOND FROM `emulator`.room_bans o
JOIN rooms r ON r.id = o.room_id JOIN users u ON u.id = o.user_id GROUP BY r.id, u.id;

INSERT INTO room_votes (room_id, user_id)
SELECT DISTINCT r.id, u.id FROM `emulator`.room_votes o
JOIN rooms r ON r.id = o.room_id JOIN users u ON u.id = o.user_id;

-- Guilds, and what people show of themselves. Both a guild and a room said whose they are; the room's
-- word is taken, which is what people saw.

INSERT INTO guilds (id, owner_id, room_id, name, description, badge, colour_one, colour_two, admission,
    members_decorate, created_at)
SELECT g.id, u.id, home.id, g.name, g.description, g.badge, g.color_one, g.color_two, g.state,
    g.rights = '1', '1970-01-01' + INTERVAL g.date_created SECOND
FROM `emulator`.guilds g JOIN users u ON u.id = g.user_id
LEFT JOIN (SELECT o.guild_id, COALESCE(MIN(IF(o.id = g.room_id, o.id, NULL)), MIN(o.id)) AS id
    FROM `emulator`.rooms o JOIN rooms r ON r.id = o.id JOIN `emulator`.guilds g ON g.id = o.guild_id
    GROUP BY o.guild_id) home ON home.guild_id = g.id;

INSERT IGNORE INTO guild_members (guild_id, user_id, standing, joined_at)
SELECT g.id, u.id, ELT(m.level_id + 1, 'owner', 'admin', 'member', 'applicant', 'barred'),
    '1970-01-01' + INTERVAL m.member_since SECOND
FROM `emulator`.guilds_members m JOIN guilds g ON g.id = m.guild_id JOIN users u ON u.id = m.user_id
WHERE m.level_id BETWEEN 0 AND 4 ORDER BY m.id;

INSERT INTO user_profiles (user_id, home_room_id, guild_id, background, stand, overlay, card, border,
    avatar_facing, avatar_offset_x, avatar_offset_y, name_order)
SELECT u.id, r.id, g.id, o.background_id, o.background_stand_id, o.background_overlay_id,
    o.background_card_id, o.background_border_id, o.profile_avatar_direction, o.profile_avatar_offset_x,
    o.profile_avatar_offset_y, COALESCE(v.display_order, 'icon-prefix-name')
FROM users u JOIN `emulator`.users o ON o.id = u.id
LEFT JOIN `emulator`.users_settings s ON s.user_id = u.id
LEFT JOIN `emulator`.user_visual_settings v ON v.user_id = u.id
LEFT JOIN rooms r ON r.id = o.home_room LEFT JOIN guilds g ON g.id = s.guild_id;

-- Furniture.

INSERT INTO articles (id, sprite, name, title, mount, width, length, height, behaviour, states, details,
    can_stack, can_walk, can_sit, can_lie, can_gift, can_trade, can_sell, can_recycle, can_group)
SELECT id, sprite_id, item_name, public_name,
    CASE LOWER(type) WHEN 's' THEN 'floor' WHEN 'i' THEN 'wall' ELSE 'none' END,
    width, length, stack_height, LEFT(interaction_type, 64), interaction_modes_count, customparams,
    allow_stack, allow_walk, allow_sit, allow_lay, allow_gift, allow_trade, allow_marketplace_sell,
    allow_recycle, allow_inventory_stack
FROM `emulator`.items_base;

INSERT INTO article_heights (article_id, state, height)
SELECT b.id, ROW_NUMBER() OVER (PARTITION BY b.id ORDER BY t.position) - 1, t.height
FROM `emulator`.items_base b
JOIN JSON_TABLE(CONCAT('[', REPLACE(JSON_QUOTE(b.multiheight), ';', '","'), ']'), '$[*]'
    COLUMNS (position FOR ORDINALITY, height VARCHAR(50) PATH '$')) t
WHERE b.multiheight LIKE '%;%' AND t.height REGEXP '^ *[0-9]*[.]?[0-9]+ *$';

INSERT INTO items (id, article_id, owner_id, room_id, x, y, z, facing, wall_place, state, allows_underpass,
    is_club_loan, limited_number, limited_to, rented_until)
SELECT i.id, a.id, u.id, r.id,
    IF(r.id IS NULL OR i.wall_pos <> '', NULL, i.x), IF(r.id IS NULL OR i.wall_pos <> '', NULL, i.y),
    IF(r.id IS NULL OR i.wall_pos <> '', NULL, i.z), IF(r.id IS NULL OR i.wall_pos <> '', NULL, i.rot),
    IF(r.id IS NULL, NULL, NULLIF(i.wall_pos, '')),
    i.extra_data, i.allow_underpass, b.item_id IS NOT NULL,
    IF(i.limited_data REGEXP '^[1-9][0-9]*:[0-9]+$', SUBSTRING_INDEX(i.limited_data, ':', -1), NULL),
    IF(i.limited_data REGEXP '^[1-9][0-9]*:[0-9]+$', SUBSTRING_INDEX(i.limited_data, ':', 1), NULL),
    IF(i.expires > 0, '1970-01-01' + INTERVAL i.expires SECOND, NULL)
FROM `emulator`.items i JOIN articles a ON a.id = i.item_id JOIN users u ON u.id = i.user_id
LEFT JOIN rooms r ON r.id = i.room_id LEFT JOIN `emulator`.builders_club_items b ON b.item_id = i.id;

INSERT INTO item_wired (item_id, setup)
SELECT i.id, o.wired_data FROM items i JOIN `emulator`.items o ON o.id = i.id WHERE o.wired_data <> '';

-- Bots and pets.

INSERT INTO bots (id, owner_id, room_id, x, y, z, facing, kind, name, motto, figure, gender, dance, effect,
    bubble, roams, speaks, is_shuffled, pause)
SELECT b.id, u.id, r.id, IF(r.id IS NULL, NULL, b.x), IF(r.id IS NULL, NULL, b.y),
    IF(r.id IS NULL, NULL, b.z), IF(r.id IS NULL, NULL, b.rot), b.type, b.name, b.motto, b.figure,
    IF(b.gender = 'F', 'female', 'male'), b.dance, b.effect, b.bubble_id, b.freeroam = '1',
    b.chat_auto = '1', b.chat_random = '1', b.chat_delay
FROM `emulator`.bots b JOIN users u ON u.id = b.user_id LEFT JOIN rooms r ON r.id = b.room_id;

-- The lines of a bot were one text, with the end of each marked.
INSERT INTO bot_lines (bot_id, position, text)
WITH RECURSIVE told (bot_id, position, line, rest) AS (
    SELECT b.id, 0, CAST('' AS CHAR(5112)), CAST(CONCAT(o.chat_lines, CHAR(13)) AS CHAR(5113))
    FROM bots b JOIN `emulator`.bots o ON o.id = b.id
    UNION ALL
    SELECT bot_id, position + 1, SUBSTRING_INDEX(rest, CHAR(13), 1),
        SUBSTRING(rest, LOCATE(CHAR(13), rest) + 1)
    FROM told WHERE rest <> ''
)
SELECT bot_id, position, LEFT(line, 512) FROM told WHERE line <> '';

INSERT IGNORE INTO bot_drinks (word, hand_item)
SELECT LOWER(TRIM(t.word)), s.item FROM `emulator`.bot_serves s
JOIN JSON_TABLE(CONCAT('[', REPLACE(JSON_QUOTE(s.`keys`), ';', '","'), ']'), '$[*]'
    COLUMNS (word VARCHAR(128) PATH '$')) t
WHERE TRIM(t.word) <> '' ORDER BY s.id;

INSERT IGNORE INTO pet_kinds (id, name)
SELECT pet_type, pet_name FROM `emulator`.pet_actions ORDER BY pet_type;

INSERT INTO pet_gestures (kind_id, mood, position, gesture)
WITH one AS (
    SELECT pet_type, happy_actions, tired_actions, random_actions, ROW_NUMBER() OVER (
        PARTITION BY pet_type ORDER BY happy_actions, tired_actions, random_actions) AS number
    FROM `emulator`.pet_actions)
SELECT k.id, l.mood, t.position, TRIM(t.gesture)
FROM pet_kinds k
JOIN (SELECT pet_type, 'happy' AS mood, happy_actions AS list FROM one WHERE number = 1
    UNION ALL SELECT pet_type, 'tired', tired_actions FROM one WHERE number = 1
    UNION ALL SELECT pet_type, 'any', random_actions FROM one WHERE number = 1) l ON l.pet_type = k.id
JOIN JSON_TABLE(CONCAT('[', REPLACE(JSON_QUOTE(l.list), ';', '","'), ']'), '$[*]'
    COLUMNS (position FOR ORDINALITY, gesture VARCHAR(16) PATH '$')) t
WHERE TRIM(t.gesture) <> '';

INSERT INTO pet_tricks (id, word, level, experience, happiness, energy)
SELECT command_id, text, required_level, reward_xp, cost_happiness, cost_energy
FROM `emulator`.pet_commands_data;

INSERT INTO pet_kind_tricks (kind_id, trick_id)
SELECT DISTINCT k.id, t.id FROM `emulator`.pet_commands c
JOIN pet_kinds k ON k.id = c.pet_id JOIN pet_tricks t ON t.id = c.command_id;

INSERT INTO pet_kind_articles (kind_id, article_id)
SELECT DISTINCT k.id, a.id FROM `emulator`.pet_items p
JOIN pet_kinds k ON k.id = p.pet_id JOIN articles a ON a.id = p.item_id;

INSERT INTO pet_lines (kind_id, occasion, text)
SELECT NULLIF(v.pet_id, 0), LOWER(v.type), v.message FROM `emulator`.pet_vocals v
LEFT JOIN pet_kinds k ON k.id = v.pet_id WHERE k.id IS NOT NULL OR v.pet_id = 0;

INSERT INTO pets (id, owner_id, room_id, x, y, z, facing, kind_id, breed, colour, name, born_at,
    experience, happiness, energy, hunger, thirst, respects, hair, hair_colour, is_saddled,
    saddle_article_id, is_for_all_riders, parts)
SELECT p.id, u.id, r.id, IF(r.id IS NULL, NULL, p.x), IF(r.id IS NULL, NULL, p.y),
    IF(r.id IS NULL, NULL, p.z), IF(r.id IS NULL, NULL, p.rot), k.id, p.race, p.color, p.name,
    '1970-01-01' + INTERVAL p.created SECOND, p.experience, p.happiness, p.energy, p.hunger, p.thirst,
    p.respect, NULLIF(p.hair_style, -1), p.hair_color, p.saddle = '1', a.id, p.ride = '1', p.gnome_data
FROM `emulator`.users_pets p JOIN users u ON u.id = p.user_id JOIN pet_kinds k ON k.id = p.type
LEFT JOIN rooms r ON r.id = p.room_id LEFT JOIN articles a ON a.id = p.saddle_item_id;

-- Chat.

INSERT INTO chat_bubbles (id, name, permission, is_sold)
SELECT b.type, LEFT(b.name, 100), p.name, b.catalog_item_id > 0
FROM `emulator`.chat_bubbles b LEFT JOIN permissions p ON p.name = b.permission COLLATE utf8mb4_unicode_ci;

INSERT INTO user_bubbles (user_id, bubble_id, received_at)
SELECT u.id, b.id, '1970-01-01' + INTERVAL NULLIF(s.timestamp, 0) SECOND
FROM `emulator`.users_chat_styles s JOIN users u ON u.id = s.user_id JOIN chat_bubbles b ON b.id = s.style_id;

INSERT INTO filtered_words (word, replacement, hides, is_reported, is_for_prefixes)
SELECT LEFT(`key`, 255), replacement, hide = '1', report = '1', prefix_only = '1' FROM `emulator`.wordfilter;

INSERT INTO room_filtered_words (room_id, word)
SELECT r.id, w.word FROM `emulator`.room_wordfilter w JOIN rooms r ON r.id = w.room_id;

INSERT INTO user_filtered_words (user_id, word)
SELECT u.id, w.word FROM `emulator`.users_wordfilter w JOIN users u ON u.id = w.user_id;

-- Bans and logs.

INSERT INTO bans (id, kind, user_id, address, machine, reason, banned_by, banned_at, ends_at)
SELECT b.id, CASE b.type WHEN 'account' THEN 'user' WHEN 'ip' THEN 'address' WHEN 'super' THEN 'all' ELSE 'machine' END,
    u.id, NULLIF(LEFT(b.ip, 45), ''), NULLIF(b.machine_id, ''), b.ban_reason, staff.id,
    '1970-01-01' + INTERVAL b.timestamp SECOND, '1970-01-01' + INTERVAL b.ban_expire SECOND
FROM `emulator`.bans b JOIN users u ON u.id = b.user_id LEFT JOIN users staff ON staff.id = b.user_staff_id;

INSERT INTO log_visits (id, room_id, user_id, entered_at, left_at)
SELECT v.id, r.id, u.id, '1970-01-01' + INTERVAL v.timestamp SECOND, '1970-01-01' + INTERVAL NULLIF(v.exit_timestamp, 0) SECOND
FROM `emulator`.room_enter_log v JOIN users u ON u.id = v.user_id LEFT JOIN rooms r ON r.id = v.room_id;

INSERT INTO log_chat (id, room_id, speaker_id, listener_id, text, said_at)
SELECT c.id, r.id, u.id, t.id, c.message, '1970-01-01' + INTERVAL c.timestamp SECOND
FROM `emulator`.chatlogs_room c JOIN users u ON u.id = c.user_from_id
LEFT JOIN users t ON t.id = c.user_to_id LEFT JOIN rooms r ON r.id = c.room_id;

INSERT INTO log_commands (id, user_id, command, arguments, has_worked, typed_at)
SELECT c.id, u.id, c.command, c.params, c.succes = 'yes', '1970-01-01' + INTERVAL c.timestamp SECOND
FROM `emulator`.commandlogs c JOIN users u ON u.id = c.user_id;

COMMIT;

-- What came along, and what stayed behind.

SELECT 'settings' AS what, (SELECT COUNT(*) FROM `emulator`.emulator_settings) AS there_were, (SELECT COUNT(*) FROM settings) AS came_along
UNION ALL SELECT 'texts', (SELECT COUNT(*) FROM `emulator`.emulator_texts), (SELECT COUNT(*) FROM texts)
UNION ALL SELECT 'ranks', (SELECT COUNT(*) FROM `emulator`.permission_ranks), (SELECT COUNT(*) FROM ranks)
UNION ALL SELECT 'permissions', (SELECT COUNT(*) FROM `emulator`.permission_definitions), (SELECT COUNT(*) FROM permissions)
UNION ALL SELECT 'users', (SELECT COUNT(*) FROM `emulator`.users), (SELECT COUNT(*) FROM users)
UNION ALL SELECT 'user_subscriptions', (SELECT COUNT(*) FROM `emulator`.users_subscriptions), (SELECT COUNT(*) FROM user_subscriptions)
UNION ALL SELECT 'rooms', (SELECT COUNT(*) FROM `emulator`.rooms), (SELECT COUNT(*) FROM rooms)
UNION ALL SELECT 'guilds', (SELECT COUNT(*) FROM `emulator`.guilds), (SELECT COUNT(*) FROM guilds)
UNION ALL SELECT 'guild_members', (SELECT COUNT(*) FROM `emulator`.guilds_members), (SELECT COUNT(*) FROM guild_members)
UNION ALL SELECT 'articles', (SELECT COUNT(*) FROM `emulator`.items_base), (SELECT COUNT(*) FROM articles)
UNION ALL SELECT 'items', (SELECT COUNT(*) FROM `emulator`.items), (SELECT COUNT(*) FROM items)
UNION ALL SELECT 'bots', (SELECT COUNT(*) FROM `emulator`.bots), (SELECT COUNT(*) FROM bots)
UNION ALL SELECT 'pets', (SELECT COUNT(*) FROM `emulator`.users_pets), (SELECT COUNT(*) FROM pets)
UNION ALL SELECT 'bans', (SELECT COUNT(*) FROM `emulator`.bans), (SELECT COUNT(*) FROM bans)
UNION ALL SELECT 'log_visits', (SELECT COUNT(*) FROM `emulator`.room_enter_log), (SELECT COUNT(*) FROM log_visits)
UNION ALL SELECT 'log_chat', (SELECT COUNT(*) FROM `emulator`.chatlogs_room), (SELECT COUNT(*) FROM log_chat)
UNION ALL SELECT 'log_commands', (SELECT COUNT(*) FROM `emulator`.commandlogs), (SELECT COUNT(*) FROM log_commands);
