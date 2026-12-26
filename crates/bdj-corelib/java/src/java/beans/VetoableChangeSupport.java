package java.beans;

import java.io.Serializable;
import java.util.Vector;

public class VetoableChangeSupport implements Serializable {
    private final Object source;
    private final Listeners listeners = new Listeners();

    public VetoableChangeSupport(Object source) {
        if (source == null) {
            throw new NullPointerException();
        }
        this.source = source;
    }

    public void addVetoableChangeListener(VetoableChangeListener listener) {
        if (listener instanceof VetoableChangeListenerProxy) {
            VetoableChangeListenerProxy proxy = (VetoableChangeListenerProxy) listener;
            addVetoableChangeListener(proxy.getPropertyName(), (VetoableChangeListener) proxy.getListener());
        } else {
            listeners.add(listener);
        }
    }

    public void removeVetoableChangeListener(VetoableChangeListener listener) {
        if (listener instanceof VetoableChangeListenerProxy) {
            VetoableChangeListenerProxy proxy = (VetoableChangeListenerProxy) listener;
            removeVetoableChangeListener(proxy.getPropertyName(), (VetoableChangeListener) proxy.getListener());
        } else {
            listeners.remove(listener);
        }
    }

    public void addVetoableChangeListener(String name, VetoableChangeListener listener) {
        listeners.add(name, unwrapped(listener));
    }

    public void removeVetoableChangeListener(String name, VetoableChangeListener listener) {
        listeners.remove(name, unwrapped(listener));
    }

    private static VetoableChangeListener unwrapped(VetoableChangeListener listener) {
        while (listener instanceof VetoableChangeListenerProxy) {
            listener = (VetoableChangeListener) ((VetoableChangeListenerProxy) listener).getListener();
        }
        return listener;
    }

    public VetoableChangeListener[] getVetoableChangeListeners() {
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
                    all.addElement(new VetoableChangeListenerProxy(names[i], (VetoableChangeListener) named[j]));
                }
            }
        }
        return (VetoableChangeListener[]) all.toArray(new VetoableChangeListener[all.size()]);
    }

    public VetoableChangeListener[] getVetoableChangeListeners(String name) {
        Object[] named = listeners.named(name);
        VetoableChangeListener[] out = new VetoableChangeListener[named.length];
        System.arraycopy(named, 0, out, 0, out.length);
        return out;
    }

    public boolean hasListeners(String name) {
        return listeners.has(name);
    }

    public void fireVetoableChange(String name, Object oldValue, Object newValue) throws PropertyVetoException {
        fireVetoableChange(new PropertyChangeEvent(source, name, oldValue, newValue));
    }

    public void fireVetoableChange(String name, int oldValue, int newValue) throws PropertyVetoException {
        fireVetoableChange(name, new Integer(oldValue), new Integer(newValue));
    }

    public void fireVetoableChange(String name, boolean oldValue, boolean newValue) throws PropertyVetoException {
        fireVetoableChange(name, Boolean.valueOf(oldValue), Boolean.valueOf(newValue));
    }

    /** A veto takes the change back from the listeners that had accepted it. */
    public void fireVetoableChange(PropertyChangeEvent event) throws PropertyVetoException {
        if (event.changesNothing()) {
            return;
        }
        Object[] concerned = listeners.concerned(event.getPropertyName());
        int told = 0;
        try {
            for (; told < concerned.length; told++) {
                ((VetoableChangeListener) concerned[told]).vetoableChange(event);
            }
        } catch (PropertyVetoException veto) {
            PropertyChangeEvent back = new PropertyChangeEvent(event.getSource(), event.getPropertyName(),
                    event.getNewValue(), event.getOldValue());
            for (int i = 0; i < told; i++) {
                try {
                    ((VetoableChangeListener) concerned[i]).vetoableChange(back);
                } catch (PropertyVetoException ignored) {
                    // Taking a change back cannot be refused.
                }
            }
            throw veto;
        }
    }
}
