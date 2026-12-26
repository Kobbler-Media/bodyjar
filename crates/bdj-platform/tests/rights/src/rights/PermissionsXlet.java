package rights;

// Makes one permission-checked call and prints the outcome.

import java.security.Permission;
import javax.tv.media.MediaSelectPermission;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;
import org.bodyjar.AppContext;

public class PermissionsXlet implements Xlet {

    private static final Permission GATED =
        new MediaSelectPermission("/MediaSelect/1", "");

    private XletContext context;

    public PermissionsXlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        this.context = ctx;
        AppContext bctx = (AppContext) ctx;
        System.out.println("perm:cast:ok");
        try {
            bctx.checkPermission(GATED);
            System.out.println("perm:granted");
        } catch (SecurityException e) {
            System.out.println("perm:denied:" + e.getMessage());
        } catch (Throwable t) {
            System.out.println("perm:escaped:" + t);
        }
        try {
            Class.forName("javax.tv.media.MediaSelectMissing");
            System.out.println("perm:linkage:loaded");
        } catch (Throwable t) {
            System.out.println("perm:linkage:faulted");
        }
        System.out.println("perm:done");
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean unconditional)
            throws XletStateChangeException {
    }
}