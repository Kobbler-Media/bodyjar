package rights;

// Tries each permission, network and storage check and prints each outcome.

import java.security.Permission;
import javax.microedition.io.Connector;
import javax.tv.media.MediaSelectPermission;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;
import org.bluray.storage.StorageManager;
import org.bodyjar.AppContext;

public class SandboxXlet implements Xlet {

    private static final Permission GATED =
        new MediaSelectPermission("/MediaSelect/1", "");

    public SandboxXlet() {
    }

    public void initXlet(XletContext ctx) throws XletStateChangeException {
        AppContext bctx = (AppContext) ctx;
        System.out.println("sbx:cast:ok");
        try {
            bctx.checkPermission(GATED);
            System.out.println("sbx:permission:granted");
        } catch (SecurityException e) {
            System.out.println("sbx:permission:denied:" + e.getMessage());
        } catch (Throwable t) {
            System.out.println("sbx:permission:escaped:" + t);
        }
        try {
            Connector.open("http://example.invalid/x");
            System.out.println("sbx:network:returned");
        } catch (Throwable t) {
            System.out.println("sbx:network:" + t.getClass().getName()
                + ":" + t.getMessage());
        }
        try {
            System.out.println("sbx:local:" + StorageManager.getLocalStoragePath());
        } catch (Throwable t) {
            System.out.println("sbx:local:" + t.getClass().getName());
        }
        try {
            System.out.println("sbx:persistent:" + StorageManager.getPersistentStoragePath());
        } catch (Throwable t) {
            System.out.println("sbx:persistent:" + t.getClass().getName());
        }
        System.out.println("sbx:done");
    }

    public void startXlet() throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean unconditional)
            throws XletStateChangeException {
    }
}