package javax.media;

public class NoDataSourceException extends MediaException {
    public NoDataSourceException() {
    }

    public NoDataSourceException(String reason) {
        super(reason);
    }
}
