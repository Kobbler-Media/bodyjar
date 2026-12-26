package java.rmi;

public class StubNotFoundException extends RemoteException {
    public StubNotFoundException(String message) {
        super(message);
    }

    public StubNotFoundException(String message, Exception cause) {
        super(message, cause);
    }
}
