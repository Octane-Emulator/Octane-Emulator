package polaris;

import polaris.hotel.guilds.Guild;

/** Stands in for the running hotel: a configuration nobody changed, and the groups an oracle names. */
public final class Emulator {
    private Emulator() {}

    public static final class Config {
        public boolean getBoolean(String key) {
            return false;
        }

        public boolean getBoolean(String key, boolean defaultValue) {
            return defaultValue;
        }
    }

    public static final class GameEnvironment {
        public GuildManager getGuildManager() {
            return new GuildManager();
        }
    }

    public static final class GuildManager {
        public Guild getGuild(int id) {
            return Guild.BY_ID.get(id);
        }
    }

    public static Config getConfig() {
        return new Config();
    }

    public static GameEnvironment getGameEnvironment() {
        return new GameEnvironment();
    }

    /** As the emulator's: every character a digit, and at least one of them. */
    public static boolean isNumeric(String string) {
        return string != null && !string.isEmpty() && string.chars().allMatch(Character::isDigit);
    }
}
