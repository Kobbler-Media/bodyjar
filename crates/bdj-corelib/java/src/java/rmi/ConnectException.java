package java.rmi;

public class ConnectException extends RemoteException {
    public ConnectException(String message) {
        super(message);
    }

    public ConnectException(String message, Exception cause) {
        super(message, cause);
    }
}
