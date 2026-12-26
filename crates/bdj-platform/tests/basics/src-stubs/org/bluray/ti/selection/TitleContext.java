package org.bluray.ti.selection;

import javax.tv.locator.Locator;
import javax.tv.service.Service;

import org.bluray.ti.Title;

public interface TitleContext {
    void start(Title title, boolean z);

    void stop();

    void destroy();

    void select(Service service);

    void select(Locator[] locators);

    Service getService();
}
