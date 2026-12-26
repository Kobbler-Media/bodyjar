package javax.media;

public class DataStarvedEvent extends StopEvent {
    public DataStarvedEvent(Controller source, int previous, int current, int target, Time mediaTime) {
        super(source, previous, current, target, mediaTime);
    }
}
