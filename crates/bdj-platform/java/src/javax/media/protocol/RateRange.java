package javax.media.protocol;

public class RateRange {
    private float current;
    private final float min;
    private final float max;
    private final boolean exact;

    public RateRange(RateRange r) {
        this(r.current, r.min, r.max, r.exact);
    }

    public RateRange(float init, float min, float max, boolean isExact) {
        this.current = init;
        this.min = min;
        this.max = max;
        this.exact = isExact;
    }

    public float setCurrentRate(float rate) {
        current = rate;
        return current;
    }

    public float getCurrentRate() {
        return current;
    }

    public float getMinimumRate() {
        return min;
    }

    public float getMaximumRate() {
        return max;
    }

    public boolean isExact() {
        return exact;
    }
}
