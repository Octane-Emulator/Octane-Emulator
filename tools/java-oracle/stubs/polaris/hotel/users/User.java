package polaris.hotel.users;

import polaris.hotel.rooms.RoomUnit;

/** Stands in for the emulator's User: what the packets say about one. */
public final class User {
    public final UserInfo info = new UserInfo();
    public final UserStats stats = new UserStats();
    public final RoomUnit unit = new RoomUnit();
    public UserCustomizationData customization;
    public int groupRole;

    public UserInfo getUserInfo() {
        return this.info;
    }

    public UserStats getUserStats() {
        return this.stats;
    }

    public RoomUnit getRoomUnit() {
        return this.unit;
    }
}
