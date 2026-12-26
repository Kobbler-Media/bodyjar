package javax.tv.service.navigation;

import javax.tv.service.SIElement;
import javax.tv.service.Service;

public interface ServiceComponent extends SIElement {
    String getName();

    String getAssociatedLanguage();

    StreamType getStreamType();

    Service getService();
}
