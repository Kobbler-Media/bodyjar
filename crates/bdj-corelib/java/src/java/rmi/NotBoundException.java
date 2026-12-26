package java.rmi;

public class NotBoundException extends Exception {
    public NotBoundException() {}

    public NotBoundException(String message) {
        super(message);
    }
}
