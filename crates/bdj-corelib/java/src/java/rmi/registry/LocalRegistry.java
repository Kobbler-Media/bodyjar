package java.rmi.registry;

import java.rmi.AlreadyBoundException;
import java.rmi.NotBoundException;
import java.rmi.Remote;
import java.util.Hashtable;

/** The names bound on one port of this machine. */
final class LocalRegistry implements Registry {
    private final Hashtable bindings = new Hashtable();

    public Remote lookup(String name) throws NotBoundException {
        Remote found = (Remote) bindings.get(name);
        if (found == null) {
            throw new NotBoundException(name);
        }
        return found;
    }

    public void bind(String name, Remote object) throws AlreadyBoundException {
        synchronized (bindings) {
            if (bindings.containsKey(name)) {
                throw new AlreadyBoundException(name);
            }
            bindings.put(name, object);
        }
    }

    public void unbind(String name) throws NotBoundException {
        if (bindings.remove(name) == null) {
            throw new NotBoundException(name);
        }
    }

    public void rebind(String name, Remote object) {
        bindings.put(name, object);
    }

    public String[] list() {
        synchronized (bindings) {
            return (String[]) bindings.keySet().toArray(new String[bindings.size()]);
        }
    }
}
