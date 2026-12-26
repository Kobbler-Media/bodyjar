package javax.media;

import java.io.Serializable;

public class Time implements Serializable {
    public static final long ONE_SECOND = 1000000000L;

    protected long nanoseconds;

    public Time(long nano) {
        nanoseconds = nano;
    }

    public Time(double seconds) {
        nanoseconds = secondsToNanoseconds(seconds);
    }

    protected long secondsToNanoseconds(double seconds) {
        return (long) (seconds * ONE_SECOND);
    }

    public long getNanoseconds() {
        return nanoseconds;
    }

    public double getSeconds() {
        return nanoseconds / (double) ONE_SECOND;
    }
}
