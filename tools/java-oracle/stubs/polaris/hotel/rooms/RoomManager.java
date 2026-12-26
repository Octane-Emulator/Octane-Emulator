package polaris.hotel.rooms;

/** Stands in for the emulator's RoomManager: a room model, as it reads one from the database. */
final class RoomManager {
    private RoomManager() {}

    static final class RoomLayoutData {
        final String name;
        final int doorX;
        final int doorY;
        final int doorDir;
        final String heightmap;

        RoomLayoutData(String name, int doorX, int doorY, int doorDir, String heightmap) {
            this.name = name;
            this.doorX = doorX;
            this.doorY = doorY;
            this.doorDir = doorDir;
            this.heightmap = heightmap;
        }
    }
}
