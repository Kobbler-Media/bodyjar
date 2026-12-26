package javax.media;

public class DurationUpdateEvent extends ControllerEvent {
    private final Time duration;

    public DurationUpdateEvent(Controller source, Time duration) {
        super(source);
        this.duration = duration;
    }

    public Time getDuration() {
        return duration;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",duration=" + duration + "]";
    }
}
