package javax.media;

public class PrefetchCompleteEvent extends TransitionEvent {
    public PrefetchCompleteEvent(Controller source, int previous, int current, int target) {
        super(source, previous, current, target);
    }
}
