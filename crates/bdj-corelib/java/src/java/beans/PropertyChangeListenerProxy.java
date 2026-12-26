package java.beans;

import java.util.EventListenerProxy;

/** A listener together with the one property it was added for. */
public class PropertyChangeListenerProxy extends EventListenerProxy implements PropertyChangeListener {
    private final String propertyName;

    public PropertyChangeListenerProxy(String propertyName, PropertyChangeListener listener) {
        super(listener);
        this.propertyName = propertyName;
    }

    public String getPropertyName() {
        return propertyName;
    }

    public void propertyChange(PropertyChangeEvent event) {
        ((PropertyChangeListener) getListener()).propertyChange(event);
    }
}
