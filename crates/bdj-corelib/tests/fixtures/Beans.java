package fix;

import java.beans.PropertyChangeEvent;
import java.beans.PropertyChangeListener;
import java.beans.PropertyChangeListenerProxy;
import java.beans.PropertyChangeSupport;
import java.beans.PropertyVetoException;
import java.beans.VetoableChangeListener;
import java.beans.VetoableChangeSupport;
import java.net.MalformedURLException;
import java.rmi.Naming;
import java.rmi.Remote;
import java.rmi.ServerError;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;

public class Beans {
    /** Logs what it hears; vetoes the new value "bad". */
    private static class Log implements PropertyChangeListener, VetoableChangeListener {
        private final String name;
        private final StringBuffer out;

        Log(String name, StringBuffer out) {
            this.name = name;
            this.out = out;
        }

        public void propertyChange(PropertyChangeEvent e) {
            out.append(name).append(':').append(e.getPropertyName()).append(' ').append(e.getOldValue()).append('>')
                    .append(e.getNewValue()).append(';');
        }

        public void vetoableChange(PropertyChangeEvent e) throws PropertyVetoException {
            propertyChange(e);
            if (name.equals("strict") && "bad".equals(e.getNewValue())) {
                throw new PropertyVetoException("no", e);
            }
        }
    }

    static String propertyChanges() {
        StringBuffer out = new StringBuffer();
        PropertyChangeSupport s = new PropertyChangeSupport("bean");
        Log all = new Log("all", out);
        Log size = new Log("size", out);
        out.append(s.hasListeners("size"));
        s.addPropertyChangeListener(all);
        s.addPropertyChangeListener("size", size);
        s.addPropertyChangeListener(new PropertyChangeListenerProxy("color", size));
        s.addPropertyChangeListener(null);
        out.append(s.hasListeners("other")).append(s.getPropertyChangeListeners().length)
                .append(s.getPropertyChangeListeners("size").length).append(s.getPropertyChangeListeners("x").length)
                .append(((PropertyChangeListenerProxy) s.getPropertyChangeListeners()[1]).getPropertyName().length() > 3);
        s.firePropertyChange("size", 1, 2);
        s.firePropertyChange("size", 2, 2);
        s.firePropertyChange("color", null, null);
        s.firePropertyChange("on", true, false);
        s.firePropertyChange(null, "a", "b");
        s.fireIndexedPropertyChange("size", 3, 7, 8);
        s.removePropertyChangeListener(all);
        s.removePropertyChangeListener("size", size);
        s.removePropertyChangeListener("nope", size);
        s.firePropertyChange("size", "x", "y");
        s.firePropertyChange("color", "x", "y");
        return out.append(s.hasListeners("size")).append(s.hasListeners("color")).toString();
    }

    static String vetoes() throws Exception {
        StringBuffer out = new StringBuffer();
        VetoableChangeSupport s = new VetoableChangeSupport("bean");
        s.addVetoableChangeListener(new Log("first", out));
        s.addVetoableChangeListener(new Log("strict", out));
        s.addVetoableChangeListener("p", new Log("last", out));
        s.fireVetoableChange("p", "old", "good");
        try {
            s.fireVetoableChange("p", "old", "bad");
        } catch (PropertyVetoException e) {
            out.append(e.getMessage()).append(e.getPropertyChangeEvent().getNewValue());
        }
        return out.append(s.getVetoableChangeListeners().length).append(s.hasListeners("p")).toString();
    }

    private static class Thing implements Remote {}

    static String registry() throws Exception {
        String at = "//localhost:39417/";
        Fix.Step lookup = new Fix.Step() {
            public Object run() throws Exception {
                return Naming.lookup(at + "x").getClass().getName();
            }
        };
        String before = Fix.thrown(lookup);
        Registry made = LocateRegistry.createRegistry(39417);
        String unbound = Fix.thrown(lookup);
        return Fix.of(before, unbound, made.list().length, Registry.REGISTRY_PORT, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Naming.lookup("http://h/x");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return LocateRegistry.getRegistry("host.invalid").list();
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return LocateRegistry.createRegistry(39417);
            }
        }), new ServerError("s", new Error("e")).getMessage());
    }
}
