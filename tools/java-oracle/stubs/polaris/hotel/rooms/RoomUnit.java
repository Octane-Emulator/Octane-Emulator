package polaris.hotel.rooms;

import java.util.Map;

/** Stands in for the emulator's RoomUnit: what the packets say about one. */
public final class RoomUnit {
    public int id;
    public RoomTile location;
    public double height;
    public RoomTile previousLocation;
    public double previousHeight;
    public RoomUserRotation head;
    public RoomUserRotation body;
    public Map<RoomUnitStatus, String> statuses = Map.of();
    public boolean idle;

    public int getId() {
        return this.id;
    }

    public short getX() {
        return this.location.x;
    }

    public short getY() {
        return this.location.y;
    }

    public double getZ() {
        return this.height;
    }

    public RoomTile getCurrentLocation() {
        return this.location;
    }

    public RoomTile getPreviousLocation() {
        return this.previousLocation;
    }

    public void setPreviousLocation(RoomTile location) {
        this.previousLocation = location;
    }

    public double getPreviousLocationZ() {
        return this.previousHeight;
    }

    public RoomUserRotation getHeadRotation() {
        return this.head;
    }

    public RoomUserRotation getBodyRotation() {
        return this.body;
    }

    public Map<RoomUnitStatus, String> getStatusMap() {
        return this.statuses;
    }

    public boolean isIdle() {
        return this.idle;
    }
}
