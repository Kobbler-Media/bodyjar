package java.beans;

import java.io.Serializable;
import java.util.Vector;

public class PropertyChangeSupport implements Serializable {
    private final Object source;
    private final Listeners listeners = new Listeners();

    public PropertyChangeSupport(Object source) {
        if (source == null) {
            throw new NullPointerException();
        }
        this.source = source;
    }

    public void addPropertyChangeListener(PropertyChangeListener listener) {
        if (listener instanceof PropertyChangeListenerProxy) {
            PropertyChangeListenerProxy proxy = (PropertyChangeListenerProxy) listener;
            addPropertyChangeListener(proxy.getPropertyName(), (PropertyChangeListener) proxy.getListener());
        } else {
            listeners.add(listener);
        }
    }

    public void removePropertyChangeListener(PropertyChangeListener listener) {
        if (listener instanceof PropertyChangeListenerProxy) {
            PropertyChangeListenerProxy proxy = (PropertyChangeListenerProxy) listener;
            removePropertyChangeListener(proxy.getPropertyName(), (PropertyChangeListener) proxy.getListener());
        } else {
            listeners.remove(listener);
        }
    }

    public void addPropertyChangeListener(String name, PropertyChangeListener listener) {
        listeners.add(name, unwrapped(listener));
    }

    public void removePropertyChangeListener(String name, PropertyChangeListener listener) {
        listeners.remove(name, unwrapped(listener));
    }

    private static PropertyChangeListener unwrapped(PropertyChangeListener listener) {
        while (listener instanceof PropertyChangeListenerProxy) {
            listener = (PropertyChangeListener) ((PropertyChangeListenerProxy) listener).getListener();
        }
        return listener;
    }

    public PropertyChangeListener[] getPropertyChangeListeners() {
        Vector all = new Vector();
        synchronized (listeners) {
            Object[] common = listeners.common();
            for (int i = 0; i < common.length; i++) {
                all.addElement(common[i]);
            }
            String[] names = listeners.names();
            for (int i = 0; i < names.length; i++) {
                Object[] named = listeners.named(names[i]);
                for (int j = 0; j < named.length; j++) {
                    all.addElement(new PropertyChangeListenerProxy(names[i], (PropertyChangeListener) named[j]));
                }
            }
        }
        return (PropertyChangeListener[]) all.toArray(new PropertyChangeListener[all.size()]);
    }

    public PropertyChangeListener[] getPropertyChangeListeners(String name) {
        Object[] named = listeners.named(name);
        PropertyChangeListener[] out = new PropertyChangeListener[named.length];
        System.arraycopy(named, 0, out, 0, out.length);
        return out;
    }

    public boolean hasListeners(String name) {
        return listeners.has(name);
    }

    public void firePropertyChange(String name, Object oldValue, Object newValue) {
        firePropertyChange(new PropertyChangeEvent(source, name, oldValue, newValue));
    }

    public void firePropertyChange(String name, int oldValue, int newValue) {
        firePropertyChange(name, new Integer(oldValue), new Integer(newValue));
    }

    public void firePropertyChange(String name, boolean oldValue, boolean newValue) {
        firePropertyChange(name, Boolean.valueOf(oldValue), Boolean.valueOf(newValue));
    }

    public void firePropertyChange(PropertyChangeEvent event) {
        if (event.changesNothing()) {
            return;
        }
        Object[] concerned = listeners.concerned(event.getPropertyName());
        for (int i = 0; i < concerned.length; i++) {
            ((PropertyChangeListener) concerned[i]).propertyChange(event);
        }
    }

    public void fireIndexedPropertyChange(String name, int index, Object oldValue, Object newValue) {
        firePropertyChange(new IndexedPropertyChangeEvent(source, name, oldValue, newValue, index));
    }

    public void fireIndexedPropertyChange(String name, int index, int oldValue, int newValue) {
        fireIndexedPropertyChange(name, index, new Integer(oldValue), new Integer(newValue));
    }

    public void fireIndexedPropertyChange(String name, int index, boolean oldValue, boolean newValue) {
        fireIndexedPropertyChange(name, index, Boolean.valueOf(oldValue), Boolean.valueOf(newValue));
    }
}
