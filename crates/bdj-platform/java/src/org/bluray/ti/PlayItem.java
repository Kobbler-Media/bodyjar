package org.bluray.ti;

import javax.tv.service.SIElement;
import javax.tv.service.navigation.ServiceComponent;

public interface PlayItem extends SIElement {
    ServiceComponent[] getComponents();
}
