package org.bluray.ti;

import javax.tv.service.navigation.ServiceComponent;

public interface TitleComponent extends ServiceComponent {
    CodingType getCodingType();

    int getStreamNumber();

    int getSubPathId();
}
