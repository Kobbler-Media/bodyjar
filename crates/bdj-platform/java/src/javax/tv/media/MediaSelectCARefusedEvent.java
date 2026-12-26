package javax.tv.media;

import javax.media.Controller;
import javax.tv.locator.Locator;

public class MediaSelectCARefusedEvent extends MediaSelectFailedEvent {
    public MediaSelectCARefusedEvent(Controller source, Locator[] selection) {
        super(source, selection);
    }
}
