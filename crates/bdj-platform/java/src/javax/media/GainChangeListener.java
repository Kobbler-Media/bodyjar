package javax.media;

import java.util.EventListener;

public interface GainChangeListener extends EventListener {
    void gainChange(GainChangeEvent gainChangeEvent);
}
