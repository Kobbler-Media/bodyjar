package javax.tv.service.navigation;

public class DeliverySystemType {
    public static final DeliverySystemType SATELLITE = new DeliverySystemType("SATELLITE");
    public static final DeliverySystemType CABLE = new DeliverySystemType("CABLE");
    public static final DeliverySystemType TERRESTRIAL = new DeliverySystemType("TERRESTRIAL");
    public static final DeliverySystemType UNKNOWN = new DeliverySystemType("UNKNOWN");

    private final String name;

    protected DeliverySystemType(String name) {
        if (name == null) throw new NullPointerException("name");
        this.name = name;
    }

    public String toString() {
        return name;
    }
}
