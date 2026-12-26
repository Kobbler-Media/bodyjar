package java.awt.image;

/** A picture's layout is not valid. */
public class RasterFormatException extends RuntimeException {
    public RasterFormatException(String message) {
        super(message);
    }
}
