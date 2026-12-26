package polaris.hotel.guilds.invitations;

import java.util.List;
import polaris.hotel.users.User;

/** Stands in for the emulator's RoomGroupRoles, which asks the hotel: here the oracle says. */
public final class RoomGroupRoles {
    private RoomGroupRoles() {}

    public static int[] of(List<User> users) {
        return users.stream().mapToInt(user -> user.groupRole).toArray();
    }
}
