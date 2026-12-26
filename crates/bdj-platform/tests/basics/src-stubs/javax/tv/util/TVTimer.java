package javax.tv.util;

public abstract class TVTimer {
    public static native TVTimer getTimer();

    // The real method also declares a checked exception, which callers here do not need.
    public abstract TVTimerSpec scheduleTimerSpec(TVTimerSpec spec);

    public abstract long getGranularity();

    public abstract long getMinRepeatInterval();

    public abstract void deschedule(TVTimerSpec spec);

    public abstract void shutdown();
}