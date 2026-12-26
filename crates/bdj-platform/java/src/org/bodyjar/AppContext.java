package org.bodyjar;

import java.security.Permission;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;

/** One application as the platform and the application itself see it. The platform keeps the state. */
public final class AppContext implements XletContext {
    private AppContext() {}

    /** The application of the calling thread, or null. */
    public static native AppContext current();

    public native Object getXletProperty(String key);

    public native void notifyDestroyed();

    public native void notifyPaused();

    public native void resumeRequest();

    public native void checkPermission(Permission permission);

    /** Queues a call to a media listener; false once the application has ended. */
    public native boolean postMedia(Callback callback);

    native Xlet newXlet();

    native void setArguments(String[] arguments);
}
