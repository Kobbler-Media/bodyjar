package java.beans;

import java.util.EventListenerProxy;

/** A listener together with the one property it was added for. */
public class VetoableChangeListenerProxy extends EventListenerProxy implements VetoableChangeListener {
    private final String propertyName;

    public VetoableChangeListenerProxy(String propertyName, VetoableChangeListener listener) {
        super(listener);
        this.propertyName = propertyName;
    }

    public String getPropertyName() {
        return propertyName;
    }

    public void vetoableChange(PropertyChangeEvent event) throws PropertyVetoException {
        ((VetoableChangeListener) getListener()).vetoableChange(event);
    }
}
