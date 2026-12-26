package javax.media.protocol;

import javax.media.Time;

public interface Positionable {
    int RoundUp = 1;
    int RoundDown = 2;
    int RoundNearest = 3;

    Time setPosition(Time time, int value);

    boolean isRandomAccess();
}
