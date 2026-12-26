package polaris.hotel.users;

import polaris.hotel.users.profile.ProfileAvatarPose;

/** Stands in for the emulator's UserInfo. */
public final class UserInfo {
    public int id;
    public String username;
    public String motto;
    public int background;
    public int stand;
    public int overlay;
    public int cardBackground;
    public int border;
    public String look;
    public UserGender gender;
    public ProfileAvatarPose pose;

    public int getId() {
        return this.id;
    }

    public String getUsername() {
        return this.username;
    }

    public String getMotto() {
        return this.motto;
    }

    public int getInfostandBg() {
        return this.background;
    }

    public int getInfostandStand() {
        return this.stand;
    }

    public int getInfostandOverlay() {
        return this.overlay;
    }

    public int getInfostandCardBg() {
        return this.cardBackground;
    }

    public int getInfostandBorder() {
        return this.border;
    }

    public String getLook() {
        return this.look;
    }

    public UserGender getGender() {
        return this.gender;
    }

    /** What the emulator sets for everybody who did not come by teleporter. */
    public String getRoomEntryMethod() {
        return "door";
    }

    public int getRoomEntryTeleportId() {
        return 0;
    }

    public ProfileAvatarPose getProfileAvatarPose() {
        return this.pose;
    }
}
