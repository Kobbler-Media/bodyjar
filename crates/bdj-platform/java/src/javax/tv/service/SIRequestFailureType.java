package javax.tv.service;

public class SIRequestFailureType {
    public static final SIRequestFailureType CANCELED = new SIRequestFailureType("CANCELED");
    public static final SIRequestFailureType DATA_UNAVAILABLE = new SIRequestFailureType("DATA_UNAVAILABLE");
    public static final SIRequestFailureType INSUFFICIENT_RESOURCES = new SIRequestFailureType("INSUFFICIENT_RESOURCES");
    public static final SIRequestFailureType UNKNOWN = new SIRequestFailureType("UNKNOWN");

    private final String name;

    protected SIRequestFailureType(String name) {
        if (name == null) throw new NullPointerException("name");
        this.name = name;
    }

    public String toString() {
        return name;
    }
}
