package polaris.hotel.guilds;

import java.util.HashMap;
import java.util.Map;

/** Stands in for the emulator's Guild: a name by id. */
public record Guild(String name) {
    public static final Map<Integer, Guild> BY_ID = new HashMap<>();

    public String getName() {
        return this.name;
    }
}
