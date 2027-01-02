-- Photos of larger rooms (camera.render.limits.*). A room with stairs or many heights easily has more than 64 walls, floors
-- and steps in sight, and then there was no photo at all; a floor of more than 32 by 32 squares lost its pattern.
-- Only hotels still on the old defaults move; a limit someone chose stays. A hotel without these rows has the new defaults.
UPDATE `emulator_settings` SET `value` = '512'
WHERE `key` = 'camera.render.limits.planes' AND `value` = '64';

UPDATE `emulator_settings` SET `value` = '2048'
WHERE `key` = 'camera.render.limits.sprites' AND `value` = '1024';

UPDATE `emulator_settings` SET `value` = '4194304'
WHERE `key` = 'camera.render.limits.plane_texture_pixels' AND `value` = '1048576';
