package java.rmi;

public class MarshalException extends RemoteException {
    public MarshalException(String message) {
        super(message);
    }

    public MarshalException(String message, Exception cause) {
        super(message, cause);
    }
}
