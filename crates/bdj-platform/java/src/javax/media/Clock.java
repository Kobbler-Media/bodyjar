package javax.media;

public interface Clock {
    Time RESET = new Time(Long.MAX_VALUE);

    void setTimeBase(TimeBase timeBase) throws IncompatibleTimeBaseException;

    void syncStart(Time time);

    void stop();

    void setStopTime(Time time);

    Time getStopTime();

    void setMediaTime(Time time);

    Time getMediaTime();

    long getMediaNanoseconds();

    Time getSyncTime();

    TimeBase getTimeBase();

    Time mapToTimeBase(Time time) throws ClockStoppedException;

    float getRate();

    float setRate(float value);
}
