package javax.media;

public interface Controller extends Clock, Duration {
    Time LATENCY_UNKNOWN = new Time(Long.MAX_VALUE);
    int Unrealized = 100;
    int Realizing = 200;
    int Realized = 300;
    int Prefetching = 400;
    int Prefetched = 500;
    int Started = 600;

    int getState();

    int getTargetState();

    void realize();

    void prefetch();

    void deallocate();

    void close();

    Time getStartLatency();

    Control[] getControls();

    Control getControl(String string);

    void addControllerListener(ControllerListener controllerListener);

    void removeControllerListener(ControllerListener controllerListener);
}
