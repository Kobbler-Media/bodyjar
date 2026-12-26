package javax.media;

public class TransitionEvent extends ControllerEvent {
    private final int previous;
    private final int current;
    private final int target;

    public TransitionEvent(Controller source, int previous, int current, int target) {
        super(source);
        this.previous = previous;
        this.current = current;
        this.target = target;
    }

    public int getPreviousState() {
        return previous;
    }

    public int getCurrentState() {
        return current;
    }

    public int getTargetState() {
        return target;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",previous=" + previous + ",current=" + current + ",target=" + target + "]";
    }
}
