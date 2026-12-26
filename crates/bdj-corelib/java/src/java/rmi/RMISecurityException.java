package java.rmi;

public class RMISecurityException extends SecurityException {
    public RMISecurityException(String name) {
        super(name);
    }

    public RMISecurityException(String name, String arg) {
        this(name);
    }
}
