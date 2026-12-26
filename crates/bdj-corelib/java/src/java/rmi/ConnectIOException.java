package java.rmi;

public class ConnectIOException extends RemoteException {
    public ConnectIOException(String message) {
        super(message);
    }

    public ConnectIOException(String message, Exception cause) {
        super(message, cause);
    }
}
