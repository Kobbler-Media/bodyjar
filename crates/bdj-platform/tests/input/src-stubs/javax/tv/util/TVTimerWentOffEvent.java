package javax.tv.util;

import java.util.EventObject;

public class TVTimerWentOffEvent extends EventObject {
    public TVTimerWentOffEvent(TVTimerSpec spec) {
        super(spec);
    }
}