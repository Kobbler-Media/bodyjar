package javax.media;

public class StopTimeChangeEvent extends ControllerEvent {
    private final Time stopTime;

    public StopTimeChangeEvent(Controller source, Time stopTime) {
        super(source);
        this.stopTime = stopTime;
    }

    public Time getStopTime() {
        return stopTime;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",stopTime=" + stopTime + "]";
    }
}
