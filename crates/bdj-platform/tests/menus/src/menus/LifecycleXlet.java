package menus;

// Prints each lifecycle call it receives.

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.system.RegisterAccess;
import org.bluray.ti.DiscManager;

public class LifecycleXlet implements Xlet {

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        print("lc:init");
        int psr31 = RegisterAccess.getInstance().getPSR(31);
        print("lc:world:psr31:" + Integer.toHexString(psr31));
        DiscManager a = DiscManager.getDiscManager();
        DiscManager b = DiscManager.getDiscManager();
        print("dm:singleton:" + (a == b));
        print("dm:disc:" + (a.getCurrentDisc() == null ? "null" : "object"));
        print("lc:done");
    }

    public void startXlet() throws XletStateChangeException {
        print("lc:start");
    }

    public void pauseXlet() {
        print("lc:pause");
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        print("lc:destroy force=" + force);
    }
}