package java.rmi;

public class ServerException extends RemoteException {
    public ServerException(String message) {
        super(message);
    }

    public ServerException(String message, Exception cause) {
        super(message, cause);
    }
}
