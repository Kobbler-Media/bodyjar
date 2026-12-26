package java.rmi.registry;

import java.rmi.AlreadyBoundException;
import java.rmi.NotBoundException;
import java.rmi.Remote;
import java.rmi.RemoteException;

/** Looks the registry up on every call, so one created later is found. */
final class RemoteRegistry implements Registry {
    private final String host;
    private final int port;

    RemoteRegistry(String host, int port) {
        this.host = host;
        this.port = port;
    }

    private Registry target() throws RemoteException {
        return LocateRegistry.connect(host, port);
    }

    public Remote lookup(String name) throws RemoteException, NotBoundException {
        return target().lookup(name);
    }

    public void bind(String name, Remote object) throws RemoteException, AlreadyBoundException {
        target().bind(name, object);
    }

    public void unbind(String name) throws RemoteException, NotBoundException {
        target().unbind(name);
    }

    public void rebind(String name, Remote object) throws RemoteException {
        target().rebind(name, object);
    }

    public String[] list() throws RemoteException {
        return target().list();
    }
}
