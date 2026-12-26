package javax.tv.util;

import java.util.EventObject;

public class TVTimerWentOffEvent extends EventObject {
    private final TVTimerSpec spec;

    public TVTimerWentOffEvent(TVTimer source, TVTimerSpec spec) {
        super(source);
        this.spec = spec;
    }

    public TVTimerSpec getTimerSpec() {
        return spec;
    }
}
