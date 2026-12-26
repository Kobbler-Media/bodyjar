package javax.media;

public class RateChangeEvent extends ControllerEvent {
    private final float rate;

    public RateChangeEvent(Controller source, float rate) {
        super(source);
        this.rate = rate;
    }

    public float getRate() {
        return rate;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",rate=" + rate + "]";
    }
}
