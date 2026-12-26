package playback;

import javax.tv.locator.Locator;
import javax.tv.locator.LocatorFactory;
import javax.tv.service.SIManager;
import javax.tv.service.Service;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.ti.PlayItem;
import org.bluray.ti.PlayList;
import org.bluray.ti.Title;

/** Prints each title's playlists and their play item counts. */
public class MetadataXlet implements Xlet {

    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        print("init");
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        print("destroy force=" + force);
    }

    public void startXlet() throws XletStateChangeException {
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        String mode = (args != null && args.length > 0) ? args[0] : "";
        print("start");
        try {
            if ("titles".equals(mode)) {
                titles();
            } else {
                print("unknown-mode:" + mode);
            }
        } catch (Exception e) {
            print("caught:runtime");
        }
        print("done");
    }

    private void titles() throws Exception {
        for (int tnum = 0; tnum <= 6; tnum++) {
            Locator loc = LocatorFactory.getInstance()
                    .createLocator("bd://" + Integer.toHexString(tnum));
            Service svc = SIManager.createInstance().getService(loc);
            print("svc" + tnum + ":" + (svc instanceof Title ? "Title" : "?"));
            Title t = (Title) svc;
            PlayList[] pls = t.getPlayLists();
            String ids = "";
            for (int i = 0; i < pls.length; i++) {
                if (i > 0) {
                    ids = ids + ",";
                }
                ids = ids + pls[i].getId();
            }
            print("title" + tnum + ":" + ids);
            for (int i = 0; i < pls.length; i++) {
                PlayItem[] items = pls[i].getPlayItems();
                print("pl:" + pls[i].getId() + ":items=" + items.length);
            }
        }
    }
}