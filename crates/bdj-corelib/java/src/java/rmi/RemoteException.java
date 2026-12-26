package java.rmi;

import java.io.IOException;

public class RemoteException extends IOException {
    public Throwable detail;

    public RemoteException() {
        initCause(null);
    }

    public RemoteException(String s) {
        super(s);
        initCause(null);
    }

    public RemoteException(String s, Throwable cause) {
        super(s);
        initCause(null);
        detail = cause;
    }

    public String getMessage() {
        String message = super.getMessage();
        return detail == null ? message : message + "; nested exception is: \n\t" + detail;
    }

    public Throwable getCause() {
        return detail;
    }
}
