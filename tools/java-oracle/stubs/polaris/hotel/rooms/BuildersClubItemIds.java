package polaris.hotel.rooms;

/** Stands in for the emulator's BuildersClubItemIds, which answers the same id where no such item is about. */
public final class BuildersClubItemIds {
    private BuildersClubItemIds() {}

    public static int toWire(int itemId) {
        return itemId;
    }
}
