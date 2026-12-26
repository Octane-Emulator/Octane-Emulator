package polaris.hotel.wired.core;

import polaris.hotel.rooms.RoomUnit;

/** Stands in for the emulator's WiredMoveCarryHelper in a room where no wired is moving anybody. */
public final class WiredMoveCarryHelper {
    private WiredMoveCarryHelper() {}

    public static boolean shouldSuppressStatusComposer(RoomUnit unit) {
        return false;
    }
}
