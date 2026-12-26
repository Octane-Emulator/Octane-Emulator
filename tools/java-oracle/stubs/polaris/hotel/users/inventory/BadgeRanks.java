package polaris.hotel.users.inventory;

import java.util.HashMap;
import java.util.Map;

/** Stands in for the emulator's BadgeRanks, which reads the leaderboard. */
public final class BadgeRanks {
    public static final Map<Integer, Integer> BY_USER = new HashMap<>();

    private BadgeRanks() {}

    public static int rankOf(int userId) {
        return BY_USER.getOrDefault(userId, -1);
    }
}
