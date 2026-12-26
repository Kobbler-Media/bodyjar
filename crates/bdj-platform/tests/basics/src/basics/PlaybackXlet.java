package basics;

import javax.media.ControllerClosedEvent;
import javax.media.ControllerErrorEvent;
import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.EndOfMediaEvent;
import javax.media.Manager;
import javax.media.MediaLocator;
import javax.media.Player;
import javax.media.PrefetchCompleteEvent;
import javax.media.RateChangeEvent;
import javax.media.RealizeCompleteEvent;
import javax.media.StartEvent;
import javax.media.StopEvent;
import javax.tv.locator.Locator;
import javax.tv.locator.LocatorFactory;
import javax.tv.service.SIManager;
import javax.tv.service.Service;
import javax.tv.service.selection.ServiceContext;
import javax.tv.service.selection.ServiceContextFactory;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.bdplus.Status;
import org.bluray.bdplus.StatusListener;
import org.bluray.media.PlaybackControl;
import org.bluray.media.UOMaskTableControl;
import org.bluray.system.RegisterAccess;
import org.bluray.ti.PlayItem;
import org.bluray.ti.PlayList;
import org.bluray.ti.Title;
import org.bluray.ti.selection.TitleContext;

/** Metadata, playback, register and title selection modes, picked by the launch argument. */
public class PlaybackXlet implements Xlet, ControllerListener {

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
            if ("metadata".equals(mode)) {
                metadata();
            } else if ("play".equals(mode)) {
                play();
            } else if ("regs".equals(mode)) {
                regs();
            } else if ("badpl".equals(mode)) {
                badpl();
            } else if ("title".equals(mode)) {
                title();
            } else {
                print("unknown-mode:" + mode);
            }
        } catch (Exception e) {
            print("caught:runtime");
        }
        print("done");
    }

    private void metadata() throws Exception {
        Locator loc = LocatorFactory.getInstance().createLocator("bd://0");
        Service svc = SIManager.createInstance().getService(loc);
        print("svc:" + (svc instanceof Title ? "Title" : "?"));
        Title t = (Title) svc;
        print("loc=" + svc.getLocator().toExternalForm());
        PlayList[] pls = t.getPlayLists();
        print("playlists=" + pls.length);
        for (int i = 0; i < pls.length; i++) {
            PlayItem[] items = pls[i].getPlayItems();
            print("pl:" + pls[i].getId() + ":items=" + items.length);
        }
    }

    private void play() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:1"));
        p.addControllerListener(this);
        p.prefetch();
        p.realize();
        p.start();
        awaitStart();
        print("state=" + p.getState());
        PlaybackControl pc = (PlaybackControl) p.getControl("org.bluray.media.PlaybackControl");
        pc.skipToPlayItem(0);
        UOMaskTableControl uo = (UOMaskTableControl) p.getControl("org.bluray.media.UOMaskTableControl");
        boolean[] tbl = uo.getMaskedUOTable();
        int n = 0;
        for (int i = 0; i < tbl.length; i++) {
            if (tbl[i]) {
                n++;
            }
        }
        print("uo-len=" + tbl.length + ",uo-true=" + n);
        p.setRate(2.0f);
        p.stop();
        p.close();
    }

    private void regs() throws Exception {
        RegisterAccess ra = RegisterAccess.getInstance();
        ra.setGPR(10, 0x1234);
        print("gpr=" + ra.getGPR(10));
        ra.setPSR(RegisterAccess.PSR_TITLE_NR, 7);
        print("psr=" + ra.getPSR(RegisterAccess.PSR_TITLE_NR));
        Status st = Status.getInstance();
        st.set(42);
        print("status=" + st.get());
        st.addListener(new StatusListener() {
            public void receive(int data) {
                print("psr102:" + data);
            }
        });
    }

    private void badpl() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:9"));
        p.addControllerListener(this);
        p.start();
        print("playing=" + (p.getState() == Player.Started));
    }

    private void title() throws Exception {
        ServiceContext sc = ServiceContextFactory.getInstance()
                .getServiceContext(null);
        print("tc:" + (sc instanceof TitleContext));
        TitleContext tc = (TitleContext) sc;
        tc.select(new Locator[] {
            LocatorFactory.getInstance().createLocator("bd://0"),
        });
        print("svc:" + (tc.getService() instanceof Title));
    }

    private boolean started;

    private synchronized void awaitStart() {
        while (!started) {
            try {
                wait();
            } catch (InterruptedException e) {
                return;
            }
        }
    }

    private synchronized void sawStart() {
        started = true;
        notifyAll();
    }

    public void controllerUpdate(ControllerEvent event) {
        if (event instanceof ControllerErrorEvent) {
            print("evt:ControllerErrorEvent");
        } else if (event instanceof PrefetchCompleteEvent) {
            print("evt:PrefetchCompleteEvent");
        } else if (event instanceof RealizeCompleteEvent) {
            print("evt:RealizeCompleteEvent");
        } else if (event instanceof StartEvent) {
            print("evt:StartEvent");
            sawStart();
        } else if (event instanceof EndOfMediaEvent) {
            print("evt:EndOfMediaEvent");
        } else if (event instanceof StopEvent) {
            print("evt:StopEvent");
        } else if (event instanceof ControllerClosedEvent) {
            print("evt:ControllerClosedEvent");
        } else if (event instanceof RateChangeEvent) {
            print("evt:RateChangeEvent");
        } else {
            print("evt:other");
        }
    }
}