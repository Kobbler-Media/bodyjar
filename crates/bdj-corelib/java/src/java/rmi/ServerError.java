package java.rmi;

public class ServerError extends RemoteException {
    public ServerError(String message, Error cause) {
        super(message, cause);
    }
}
