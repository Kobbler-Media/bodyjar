package java.rmi;

public class UnmarshalException extends RemoteException {
    public UnmarshalException(String message) {
        super(message);
    }

    public UnmarshalException(String message, Exception cause) {
        super(message, cause);
    }
}
