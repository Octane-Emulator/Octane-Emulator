package polaris.hotel.wired.core;

import polaris.hotel.rooms.RoomUnit;

/** Stands in for the emulator's WiredUserMovementHelper in a room where no wired is moving anybody. */
public final class WiredUserMovementHelper {
    private WiredUserMovementHelper() {}

    public static boolean shouldSuppressStatusComposer(RoomUnit unit) {
        return false;
    }
}
