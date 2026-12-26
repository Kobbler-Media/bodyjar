package java.rmi;

public class ServerRuntimeException extends RemoteException {
    public ServerRuntimeException(String message, Exception cause) {
        super(message, cause);
    }
}
