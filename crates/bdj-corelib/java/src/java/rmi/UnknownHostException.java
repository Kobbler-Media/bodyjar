package java.rmi;

public class UnknownHostException extends RemoteException {
    public UnknownHostException(String message) {
        super(message);
    }

    public UnknownHostException(String message, Exception cause) {
        super(message, cause);
    }
}
