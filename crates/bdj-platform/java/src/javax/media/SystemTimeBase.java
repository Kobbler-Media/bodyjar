package javax.media;

public final class SystemTimeBase implements TimeBase {
    private static long start = -1;

    public long getNanoseconds() {
        long now = System.currentTimeMillis();
        synchronized (SystemTimeBase.class) {
            if (start < 0) start = now;
            return (now - start) * 1000000L;
        }
    }

    public Time getTime() {
        return new Time(getNanoseconds());
    }
}
