package javax.media;

public class CachingControlEvent extends ControllerEvent {
    private final CachingControl cacheControl;
    private final long progress;

    public CachingControlEvent(Controller source, CachingControl cacheControl, long progress) {
        super(source);
        this.cacheControl = cacheControl;
        this.progress = progress;
    }

    public CachingControl getCachingControl() {
        return cacheControl;
    }

    public long getContentProgress() {
        return progress;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",cacheControl=" + cacheControl + ",progress=" + progress + "]";
    }
}
