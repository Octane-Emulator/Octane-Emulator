package polaris.hotel.rooms;

/** Stands in for the emulator's Room: a floor and how high its walls are. */
public final class Room {
    private final RoomLayout layout;
    private final int wallHeight;

    public Room(RoomLayout layout, int wallHeight) {
        this.layout = layout;
        this.wallHeight = wallHeight;
    }

    public RoomLayout getLayout() {
        return this.layout;
    }

    public int getWallHeight() {
        return this.wallHeight;
    }
}
