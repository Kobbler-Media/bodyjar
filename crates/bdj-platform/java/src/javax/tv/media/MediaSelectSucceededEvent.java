package javax.tv.media;

import javax.media.Controller;
import javax.tv.locator.Locator;

public class MediaSelectSucceededEvent extends MediaSelectEvent {
    public MediaSelectSucceededEvent(Controller source, Locator[] selection) {
        super(source, selection);
    }
}
