-- What is for sale and what has been sold, for the emulator's own answers and for ours. Days are counted from today.
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits) VALUES
    (7, 'ada', '', '', 1, '', '', '', 1000),
    (8, 'bob', '', '', 1, '', '', '', 1000),
    (9, 'eve', '', '', 1, '', '', '', 1000);
INSERT INTO users_settings (user_id) VALUES (7), (8), (9);
DELETE FROM items_base WHERE id BETWEEN 900 AND 906;
INSERT INTO items_base (id, sprite_id, item_name, public_name, type, allow_marketplace_sell) VALUES
    (900, 4001, 'chair', 'A Chair', 's', 1),
    (901, 4002, 'poster', 'Poster', 'i', 1),
    (902, 4003, 'throne', '100% Throne', 's', 1),
    (903, 4004, 'nft_cup', 'Cup', 's', 1),
    (904, 4005, 'nft_flag', 'Flag_x', 'i', 1),
    (905, 4006, 'lamp', 'Lamp', 's', 1);
DELETE FROM catalog_items;
INSERT INTO catalog_items (id, item_ids, page_id, catalog_name) VALUES
    (1, '905', 1, 'A chair to read by'),
    (2, '902;900', 1, 'set'),
    (3, '901*2', 1, 'wall_x');
INSERT INTO items (id, user_id, item_id, extra_data, limited_data) VALUES
    (1, -1, 900, '1', '0:0'), (2, -1, 900, '', '0:0'), (3, -1, 900, '', '0:0'), (4, -1, 900, '', '0:0'),
    (5, -1, 901, '12', '0:0'), (6, -1, 901, '12', '0:0'), (7, -1, 901, '13', '0:0'),
    (8, -1, 902, '', '50:3'), (9, -1, 902, '', '50:4'), (10, -1, 902, '', '0:0'),
    (11, -1, 903, '', '0:0'), (12, -1, 903, '', '0:0'), (13, -1, 904, '', '0:0'), (14, -1, 903, '', '0:0'),
    (15, -1, 905, '', '0:0'), (16, -1, 905, '', '0:0'), (17, -1, 905, '', '0:0'),
    (20, 8, 900, '', '0:0'), (21, 8, 900, '', '0:0'), (22, 8, 900, '', '0:0'), (23, 8, 901, '12', '0:0'),
    (24, 8, 901, '13', '0:0'), (25, 8, 903, '', '0:0'), (26, 8, 903, '', '0:0'), (27, 8, 903, '', '0:0'),
    (28, 8, 905, '', '0:0'), (29, 8, 900, '', '0:0'), (30, 8, 900, '', '0:0'),
    (40, 7, 900, '', '0:0'), (41, 7, 903, '', '0:0'), (42, 8, 900, '', '0:0');
INSERT INTO marketplace_items (id, item_id, user_id, price, timestamp, state, nft, recipient_id) VALUES
    (1, 1, 7, 150, UNIX_TIMESTAMP() - 30, 1, 0, 0),
    (2, 2, 7, 99, UNIX_TIMESTAMP() - 30, 1, 0, 0),
    (3, 3, 9, 99, UNIX_TIMESTAMP() - 30, 1, 0, 0),
    (4, 4, 7, 5, 1000, 1, 0, 0),
    (5, 5, 7, 40, UNIX_TIMESTAMP() - 90, 1, 0, 0),
    (6, 6, 9, 30, UNIX_TIMESTAMP() - 90, 1, 0, 0),
    (7, 7, 9, 35, UNIX_TIMESTAMP() - 90, 1, 0, 0),
    (8, 8, 7, 5000, UNIX_TIMESTAMP() - 90, 1, 0, 0),
    (9, 9, 7, 4000, UNIX_TIMESTAMP() - 90, 1, 0, 0),
    (10, 10, 9, 3000, UNIX_TIMESTAMP() - 90, 1, 0, 0),
    (11, 11, 7, 20, UNIX_TIMESTAMP() - 200000, 1, 1, 0),
    (12, 12, 9, 25, UNIX_TIMESTAMP() - 30, 1, 1, 0),
    (13, 13, 7, 60, UNIX_TIMESTAMP() - 30, 1, 1, 0),
    (14, 14, 9, 70, UNIX_TIMESTAMP() - 30, 1, 0, 0),
    (15, 15, 7, 10, UNIX_TIMESTAMP() - 30, 1, 0, 8),
    (16, 16, 9, 1000000001, UNIX_TIMESTAMP() - 30, 1, 0, 0),
    (17, 17, 9, 11, UNIX_TIMESTAMP() - 630, 1, 0, 8);
INSERT INTO marketplace_items (id, item_id, user_id, price, timestamp, sold_timestamp, state, nft, recipient_id, seller_claimed) VALUES
    (20, 20, 7, 100, 5000, UNIX_TIMESTAMP(CURDATE()), 2, 0, 0, 1),
    (21, 21, 7, 101, 5000, UNIX_TIMESTAMP(CURDATE()), 2, 0, 0, 1),
    (22, 22, 9, 80, 5000, UNIX_TIMESTAMP(CURDATE()) - 169200, 2, 0, 0, 1),
    (23, 23, 9, 33, 5000, UNIX_TIMESTAMP(CURDATE()), 2, 0, 0, 1),
    (24, 24, 9, 44, 5000, UNIX_TIMESTAMP(CURDATE()) - 82800, 2, 0, 0, 1),
    (25, 25, 9, 15, 5000, UNIX_TIMESTAMP(CURDATE()), 2, 1, 0, 1),
    (26, 26, 9, 18, 5000, UNIX_TIMESTAMP(CURDATE()) - 255600, 2, 1, 0, 1),
    (27, 27, 9, 90, 5000, UNIX_TIMESTAMP(CURDATE()) - 1724400, 2, 1, 0, 1),
    (28, 28, 9, 500, 5000, UNIX_TIMESTAMP(CURDATE()), 2, 0, 8, 1),
    (29, 29, 9, 700, 5000, UNIX_TIMESTAMP(CURDATE()) - 1724400, 2, 0, 0, 1),
    (30, 30, 7, 60, 5000, 1700000000, 2, 0, 0, 0);
