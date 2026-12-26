package java.rmi;

import java.net.MalformedURLException;
import java.rmi.registry.LocateRegistry;
import java.rmi.registry.Registry;

/** Names of the form {@code [rmi:][//host[:port]/]name}. */
public final class Naming {
    private final String prefix;
    private final Registry registry;
    private final String name;

    private Naming(String url) throws MalformedURLException, RemoteException {
        String rest = url.startsWith("rmi:") ? url.substring(4) : url;
        int slash = rest.indexOf('/');
        int colon = rest.indexOf(':');
        if (colon >= 0 && (slash < 0 || colon < slash) || rest.indexOf('#') >= 0 || rest.indexOf('?') >= 0) {
            throw new MalformedURLException("invalid URL String: " + url);
        }
        String host = "";
        int port = Registry.REGISTRY_PORT;
        String authority = "";
        if (rest.startsWith("//")) {
            int end = rest.indexOf('/', 2);
            authority = end < 0 ? rest.substring(2) : rest.substring(2, end);
            rest = end < 0 ? "" : rest.substring(end);
            colon = authority.indexOf(':');
            host = colon < 0 ? authority : authority.substring(0, colon);
            try {
                port = colon < 0 ? port : Integer.parseInt(authority.substring(colon + 1));
            } catch (NumberFormatException e) {
                throw new MalformedURLException("invalid port in URL String: " + url);
            }
        }
        prefix = "//" + authority + "/";
        registry = LocateRegistry.getRegistry(host, port);
        name = rest.startsWith("/") ? rest.substring(1) : rest;
    }

    public static Remote lookup(String name) throws NotBoundException, MalformedURLException, RemoteException {
        Naming at = new Naming(name);
        return at.registry.lookup(at.name);
    }

    public static void bind(String name, Remote object)
            throws AlreadyBoundException, MalformedURLException, RemoteException {
        Naming at = new Naming(name);
        at.registry.bind(at.name, checked(object));
    }

    public static void unbind(String name) throws RemoteException, NotBoundException, MalformedURLException {
        Naming at = new Naming(name);
        at.registry.unbind(at.name);
    }

    public static void rebind(String name, Remote object) throws RemoteException, MalformedURLException {
        Naming at = new Naming(name);
        at.registry.rebind(at.name, checked(object));
    }

    public static String[] list(String name) throws RemoteException, MalformedURLException {
        Naming at = new Naming(name);
        String[] names = at.registry.list();
        for (int i = 0; i < names.length; i++) {
            names[i] = at.prefix + names[i];
        }
        return names;
    }

    private static Remote checked(Remote object) {
        if (object == null) {
            throw new NullPointerException("cannot bind to null");
        }
        return object;
    }
}
