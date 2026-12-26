package javax.tv.media;

import javax.media.Controller;
import javax.tv.locator.Locator;

public class MediaSelectFailedEvent extends MediaSelectEvent {
    public MediaSelectFailedEvent(Controller source, Locator[] selection) {
        super(source, selection);
    }
}
