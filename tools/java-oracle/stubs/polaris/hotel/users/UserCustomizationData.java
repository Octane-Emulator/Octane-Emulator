package polaris.hotel.users;

/** Stands in for the emulator's UserCustomizationData, which reads the user's inventory. */
public final class UserCustomizationData {
    public String nickIcon;
    public String displayOrder;
    public String prefixText;
    public String prefixColor;
    public String prefixIcon;
    public String prefixEffect;
    public String prefixFont;

    public static UserCustomizationData fromUser(User user) {
        return user.customization;
    }
}
