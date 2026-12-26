package javax.tv.util;

import java.util.EventListener;

public interface TVTimerWentOffListener extends EventListener {
    void timerWentOff(TVTimerWentOffEvent e);
}