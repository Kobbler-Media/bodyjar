package javax.tv.service;

import javax.tv.locator.Locator;

public abstract class SIManager {
    public static native SIManager createInstance();

    public abstract Service getService(Locator locator);
}
