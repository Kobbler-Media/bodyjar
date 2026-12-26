package basics;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;
import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceProxy;
import org.davic.resources.ResourceStatusEvent;
import org.davic.resources.ResourceStatusListener;
import org.dvb.application.AppID;
import org.dvb.application.AppStateChangeEvent;
import org.dvb.application.AppStateChangeEventListener;
import org.dvb.event.UserEvent;
import org.dvb.event.UserEventAvailableEvent;
import org.dvb.event.UserEventRepository;
import org.dvb.event.UserEventListener;
import org.dvb.event.EventManager;

/** Routes lifecycle, user events and resource requests; several copies run side by side. */
public class EventXlet implements Xlet, UserEventListener, ResourceClient,
        ResourceStatusListener {

    /** The runtime classes have no static fields, so the key codes are defined here. */
    static final int VK_RIGHT = 39;
    static final int VK_LEFT = 37;

    private static boolean releaseAccept = true;

    /** When set, the exclusiveLeft holder refuses release while the others follow releaseAccept. */
    private static boolean mixedRefuse = false;

    private XletContext ctx;
    private String tag = "?";
    private String mode = "none";

    public static void print(String s) {
        System.out.println(s);
    }

    public static void setReleaseAccept(boolean v) {
        releaseAccept = v;
    }

    public static void setMixedRefuse(boolean v) {
        mixedRefuse = v;
    }

    public static AppStateChangeEventListener makeStateListener(final String tag) {
        return new AppStateChangeEventListener() {
            public void stateChange(AppStateChangeEvent e) {
                print("state:" + tag + ":" + e.getFromState() + "->" + e.getToState()
                        + ":f=" + e.hasFailed());
            }
        };
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        AppID id = (AppID) context.getXletProperty("org.dvb.application.appid");
        tag = String.valueOf(id.getAID());
        print("init:" + tag + ":" + id.getOID());
    }

    public void startXlet() throws XletStateChangeException {
        print("start:" + tag);
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        if (args != null && args.length > 0) {
            mode = args[0];
        }
        EventManager em = EventManager.getInstance();
        em.addResourceStatusEventListener(this);
        UserEventRepository repo = new UserEventRepository("repo-" + tag);
        repo.addKey(VK_RIGHT);
        if ("shared".equals(mode)) {
            em.addUserEventListener(this, repo);
            print("registered:shared:" + tag);
        } else if ("exclusive".equals(mode)) {
            boolean ok = em.addUserEventListener(this, this, repo);
            print("registered:exclusive:" + tag + ":" + ok);
        } else if ("exclusiveLeft".equals(mode)) {
            UserEventRepository leftRepo = new UserEventRepository("repo-" + tag);
            leftRepo.addKey(VK_LEFT);
            boolean ok = em.addUserEventListener(this, this, leftRepo);
            print("registered:exclusiveLeft:" + tag + ":" + ok);
        } else if ("exclusiveBoth".equals(mode)) {
            repo.addKey(VK_LEFT);
            boolean ok = em.addUserEventListener(this, this, repo);
            print("registered:exclusiveBoth:" + tag + ":" + ok);
        } else if ("remove".equals(mode)) {
            em.addUserEventListener(this, repo);
            em.removeUserEventListener(this);
            print("registered:removed:" + tag);
        }
    }

    public void pauseXlet() {
        print("pause:" + tag);
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        print("destroy:" + tag + ":" + force);
    }

    public void userEventReceived(UserEvent e) {
        print("ue:" + tag + ":" + e.getType() + ":" + e.getCode());
    }

    public boolean requestRelease(ResourceProxy proxy, Object clientData) {
        print("request-release:" + tag);
        if (mixedRefuse && "exclusiveLeft".equals(mode)) {
            return false;
        }
        return releaseAccept;
    }

    public void release(ResourceProxy proxy) {
        print("release:" + tag);
    }

    public void notifyRelease(ResourceProxy proxy) {
        print("notify-release:" + tag);
    }

    public void statusChanged(ResourceStatusEvent e) {
        String kind = (e instanceof UserEventAvailableEvent) ? "available" : "unavailable";
        print("status:" + tag + ":" + kind);
    }
}