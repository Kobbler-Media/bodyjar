package javax.tv.util;

public abstract class TVTimer {
    /** The timer of the calling application, null outside one. */
    public static native TVTimer getTimer();

    public abstract TVTimerSpec scheduleTimerSpec(TVTimerSpec t) throws TVTimerScheduleFailedException;

    public abstract void deschedule(TVTimerSpec t);

    public abstract long getMinRepeatInterval();

    public abstract long getGranularity();
}
