package java.beans;

public class PropertyVetoException extends Exception {
    private final PropertyChangeEvent event;

    public PropertyVetoException(String message, PropertyChangeEvent event) {
        super(message);
        this.event = event;
    }

    public PropertyChangeEvent getPropertyChangeEvent() {
        return event;
    }
}
