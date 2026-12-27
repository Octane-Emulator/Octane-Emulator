INSERT INTO items_base (id, sprite_id, item_name, public_name, type, interaction_type, allow_gift, allow_trade, allow_recycle, effect_id_male) VALUES
    ('1', '101', 'chair', 'Chair', 's', 'default', '1', '1', '1', '0'),
    ('2', '102', 'table', 'Table', 's', 'default', '1', '1', '0', '0'),
    ('3', '103', 'poster', 'Poster', 'i', 'default', '1', '0', '1', '0'),
    ('4', '104', 'CF_50_bar', 'Bar', 's', 'default', '1', '1', '1', '0'),
    ('5', '105', 'ACH_Badge1', 'Badge', 'b', 'default', '1', '0', '0', '0'),
    ('6', '106', 'avatar_effect5', 'Effect', 'e', 'default', '1', '0', '0', '5'),
    ('7', '107', 'effect_plain', 'Effect', 'e', 'default', '1', '0', '0', '0'),
    ('8', '108', 'bot_bartender', 'Bot', 'r', 'default', '1', '0', '0', '0'),
    ('9', '109', 'robot', 'Bot', 'r', 'default', '1', '0', '0', '0'),
    ('10', '110', 'a0 pet0', 'Pet', 'p', 'default', '1', '0', '0', '0'),
    ('11', '111', 'gld_chair', 'Guild chair', 's', 'guild_furni', '1', '1', '1', '0'),
    ('12', '112', 'lamp', 'Lamp', 's', 'default', '0', '1', '1', '0'),
    ('13', '113', 'wallpaper', 'Paper', 'i', 'default', '1', '1', '1', '0'),
    ('14', '114', 'DEAL_HC_1', 'Club', 'h', 'default', '1', '1', '1', '0'),
    ('15', '115', 'droid', 'Droid', 'r', 'default', '1', '1', '1', '0');

INSERT INTO chat_bubbles (type, name, permission, catalog_item_id) VALUES (300, 'GOLD', '', 32);

INSERT INTO catalog_pages (id, parent_id, page_layout, caption_save, caption, icon_image, min_rank, order_num, visible, enabled, club_only, catalog_mode, page_headline, page_teaser, page_special, page_text1, page_text2, page_text_details, page_text_teaser, includes) VALUES
    ('1', '-1', 'frontpage_featured', 'front', 'Voorpagina ë', '1', '1', '1', '1', '1', '0', 'NORMAL', 'head', 'a;b;;', '', 'one', 'two', 'three', 'four', ''),
    ('2', '-1', 'page_heading', 'furni', 'Furniture', '2', '1', '2', '1', '1', '0', 'BOTH', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('3', '2', 'default_3x3', 'chairs', 'Chairs', '3', '1', '9', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('4', '2', 'trophies', 'tables', 'Tables', '4', '1', '3', '1', '1', '1', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', '3;9;x;99'),
    ('5', '-1', 'default_3x3', 'staff', 'Staff', '5', '6', '3', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('6', '5', 'spaces_new', 'below', 'Below', '6', '1', '1', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('7', '-1', 'info_rentables', 'hidden', 'Hidden', '7', '1', '4', '0', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one||two||', 'two', 'three', 'four', ''),
    ('8', '-1', 'soundmachine', 'shut', 'Shut', '8', '1', '4', '1', '0', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('9', '-1', 'single_bundle', 'bundles', 'Bundles', '9', '1', '4', '1', '1', '0', 'BUILDER', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('10', '-1', 'recycler', 'recycler', 'Recycler', '10', '1', '5', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('11', '-1', 'marketplace', 'market', 'Market', '11', '1', '5', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('12', '77', 'pets', 'lost', 'Lost', '12', '1', '5', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('13', '-1', 'sold_ltd_items', 'gone', 'Gone', '13', '1', '6', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('14', '-1', 'info_pets', 'pets', 'Pets', '14', '1', '7', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('15', '-1', 'bots', 'bots', 'Bots', '15', '1', '7', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('16', '-1', 'default_3x3', 'New_Additions', 'New', '16', '1', '8', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', '3'),
    ('17', '-1', 'frontpage', 'old', 'Old front', '17', '1', '8', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', ''),
    ('18', '-1', 'recent_purchases', 'recent', 'Recent', '18', '1', '8', '1', '1', '0', 'NORMAL', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four', '');

INSERT INTO catalog_items (id, item_ids, page_id, catalog_name, cost_credits, cost_points, points_type, amount, limited_stack, limited_sells, order_number, offer_id, extradata, have_offer, club_only, rent_days, habbicon_id) VALUES
    ('1', '1', '3', 'chair', '3', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('2', '2', '3', 'table', '3', '2', '5', '1', '0', '0', '1', '900', '', '0', '1', '0', '0'),
    ('3', '2', '3', 'five tables', '3', '0', '0', '5', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('4', '1:2;2;12:0;', '9', 'bundle', '3', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('5', '@4;@3:2;1', '9', 'bundle of bundles', '3', '0', '0', '1', '0', '0', '5', '901', '', '1', '0', '0', '0'),
    ('6', '4', '3', 'bar', '50', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('7', '5', '3', 'badge', '1', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('8', '6', '3', 'effect', '1', '0', '0', '1', '0', '0', '5', '-1', '3600', '1', '0', '0', '0'),
    ('9', '7', '3', 'effect for good', '1', '0', '0', '1', '0', '0', '5', '-1', 'permanent', '1', '0', '0', '0'),
    ('10', '7', '3', 'effect for a day', '1', '0', '0', '1', '0', '0', '5', '-1', 'x', '1', '0', '0', '0'),
    ('11', '8', '15', 'bot', '1', '0', '0', '1', '0', '0', '5', '-1', 'name:Bob;figure:hd-1-1;motto:x', '1', '0', '0', '0'),
    ('12', '8', '15', 'bot without', '1', '0', '0', '1', '0', '0', '5', '-1', 'name:Bob', '1', '0', '0', '0'),
    ('13', '15', '15', 'droid', '1', '0', '0', '1', '0', '0', '5', '-1', 'figure:hd-1-1', '1', '0', '0', '0'),
    ('14', '10', '14', 'a0 pet0', '1', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('15', '11', '3', 'guild chair', '1', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('16', '12', '3', 'lamp', '1', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('17', '13', '6', 'wallpaper_single_101', '1', '0', '0', '1', '0', '0', '5', '-1', '', '1', '0', '0', '0'),
    ('18', '3', '6', 'poster 7', '1', '0', '0', '1', '0', '0', '5', '-1', '7', '1', '0', '0', '0'),
    ('19', '1', '3', 'SONG one', '1', '0', '0', '1', '0', '0', '5', '-1', '19', '1', '0', '0', '0'),
    ('20', '1', '3', 'rare chair', '1', '0', '0', '1', '3', '1', '2', '-1', '', '1', '0', '0', '0'),
    ('21', '1', '3', 'rarest chair', '1', '0', '0', '1', '2', '2', '2', '-1', '', '1', '0', '0', '0'),
    ('22', '1', '3', 'raised chair', '1', '0', '0', '1', '5', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('23', '1', '3', 'fresh chair', '1', '0', '0', '1', '4', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('24', '1', '3', 'oversold chair', '1', '0', '0', '1', '1', '2', '2', '-1', '', '1', '0', '0', '0'),
    ('25', '1', '3', 'cheap chair', '-1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('26', '0', '3', 'icon', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '12'),
    ('27', '0', '3', 'nothing', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('28', '99', '3', 'not there', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('29', '1', '3', 'rented chair', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '7', '0'),
    ('30', '14', '3', 'HABBO_CLUB_1', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('31', '1:3', '3', 'three chairs', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('32', '1', '3', 'golden bubble', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('33', '1', '3', 'cf_like', '1', '0', '0', '1', '0', '0', '2', '-1', '', '1', '0', '0', '0'),
    ('34', '9', '15', 'robot', '1', '0', '0', '1', '0', '0', '5', '900', 'x', '1', '0', '0', '0'),
    ('35', '1', '6', 'fewer than sold', '1', '0', '0', '1', '1', '0', '5', '-1', '', '1', '0', '0', '0');

INSERT INTO catalog_items_limited (catalog_item_id, number, user_id) VALUES
    ('20', '1', '7'), ('20', '2', '0'), ('20', '3', '0'), ('21', '1', '7'), ('21', '2', '8'), ('22', '1', '0'), ('22', '2', '7'), ('35', '1', '0'), ('35', '2', '0');

INSERT INTO catalog_pages_bc (id, parent_id, page_layout, caption, icon_image, order_num, visible, enabled, page_headline, page_teaser, page_special, page_text1, page_text2, page_text_details, page_text_teaser) VALUES
    ('1', '-1', 'builders_club_frontpage', 'Builders', '1', '1', '1', '1', 'head', 'teaser', NULL, 'one', NULL, NULL, NULL),
    ('2', '1', 'default_3x3', 'Lent chairs', '1', '1', '1', '1', 'head', 'teaser', 'special', 'one', 'two', 'three', 'four');

INSERT INTO catalog_items_bc (id, item_ids, page_id, catalog_name, order_number, extradata) VALUES
    ('1', '1', '2', 'lent chair', '2', ''), ('2', '3', '2', 'lent poster', '1', '4');

INSERT INTO catalog_featured_pages (slot_id, image, caption, type, expire_timestamp, page_name, page_id, product_name) VALUES
    ('3', 'c.png', 'Third', 'product_name', '-1', '', '0', 'chair'),
    ('1', 'a.png', 'First', 'page_name', '0', 'chairs', '0', ''),
    ('2', 'b.png', 'Second', 'page_id', '0', '', '4', ''),
    ('4', 'd.png', 'Past', 'page_id', '1000', '', '4', '');

INSERT INTO gift_wrappers (sprite_id, item_id, type) VALUES
    ('3372', '1', 'wrapper'), ('3379', '2', 'wrapper'), ('17', '3', 'wrapper'), ('33', '4', 'wrapper'), ('187', '5', 'gift'), ('188', '6', 'gift'), ('3', '7', 'gift');

INSERT INTO logs_shop_purchases (timestamp, user_id, catalog_item_id) VALUES
    ('100', '1', '1'), ('200', '1', '2'), ('300', '1', '1'), ('250', '1', '14'), ('260', '2', '3'), ('270', '1', '999'), ('280', '1', '5');

INSERT INTO emulator_settings (`key`, `value`) VALUES
    ('hotel.catalog.items.display.ordernum', '1'), ('catalog.ltd.page.soldout', '13'),
    ('hotel.ecotron.enabled', '0'), ('hotel.marketplace.enabled', '1'), ('recycler.value', '20'),
    ('hotel.gifts.special.price', '4'), ('discount.max.allowed.items', '5000'),
    ('discount.additional.thresholds', '99;x;40');
