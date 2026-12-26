package java.rmi.registry;

import java.net.InetAddress;
import java.rmi.ConnectException;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.rmi.UnknownHostException;
import java.util.Hashtable;

/** Registries live inside the machine: other hosts cannot be reached. */
public final class LocateRegistry {
    private static final Hashtable REGISTRIES = new Hashtable();

    private LocateRegistry() {}

    public static Registry getRegistry() throws RemoteException {
        return getRegistry(null, Registry.REGISTRY_PORT);
    }

    public static Registry getRegistry(int port) throws RemoteException {
        return getRegistry(null, port);
    }

    public static Registry getRegistry(String host) throws RemoteException {
        return getRegistry(host, Registry.REGISTRY_PORT);
    }

    /** Never fails: a registry that is not there fails each call made on it. */
    public static Registry getRegistry(String host, int port) throws RemoteException {
        return new RemoteRegistry(host, port <= 0 ? Registry.REGISTRY_PORT : port);
    }

    public static Registry createRegistry(int port) throws RemoteException {
        synchronized (REGISTRIES) {
            Integer key = new Integer(port);
            if (REGISTRIES.containsKey(key)) {
                throw new java.rmi.server.ExportException("internal error: ObjID already in use");
            }
            Registry created = new LocalRegistry();
            REGISTRIES.put(key, created);
            return created;
        }
    }

    static Registry connect(String host, int port) throws RemoteException {
        Registry found = null;
        try {
            if (InetAddress.getByName(host).isLoopbackAddress()) {
                found = (Registry) REGISTRIES.get(new Integer(port));
            }
        } catch (java.net.UnknownHostException e) {
            throw new UnknownHostException("Unknown host: " + host, e);
        }
        if (found == null) {
            throw new ConnectException("Connection refused to host: " + host,
                    new java.net.ConnectException("Connection refused"));
        }
        return found;
    }
}
