package javax.tv.service.selection;

import javax.tv.xlet.XletContext;

public abstract class ServiceContextFactory {
    public static native ServiceContextFactory getInstance();

    public abstract ServiceContext getServiceContext(XletContext xletContext);
}
