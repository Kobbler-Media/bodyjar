package java.net;

import java.io.IOException;

public class HttpRetryException extends IOException {
    private final int code;
    private final String location;

    public HttpRetryException(String detail, int code) {
        this(detail, code, null);
    }

    public HttpRetryException(String detail, int code, String location) {
        super(detail);
        this.code = code;
        this.location = location;
    }

    public int responseCode() {
        return code;
    }

    public String getReason() {
        return getMessage();
    }

    public String getLocation() {
        return location;
    }
}
