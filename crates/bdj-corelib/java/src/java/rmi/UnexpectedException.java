package java.rmi;

public class UnexpectedException extends RemoteException {
    public UnexpectedException(String message) {
        super(message);
    }

    public UnexpectedException(String message, Exception cause) {
        super(message, cause);
    }
}
