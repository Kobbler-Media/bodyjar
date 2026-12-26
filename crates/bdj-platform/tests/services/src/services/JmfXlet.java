package services;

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
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.system.RegisterAccess;
import org.bluray.ti.PlayList;
import org.bluray.ti.Title;

/** Picks playlists from disc data and drives a JMF player through them. */
public class JmfXlet implements Xlet, ControllerListener {
    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
        print("jm:init");
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }

    public void startXlet() throws XletStateChangeException {
        print("jm:start");
        try {
            run();
        } catch (Exception e) {
            print("jm:caught:runtime");
        }
        print("jm:done");
    }

    private void run() throws Exception {
        int psr31 = RegisterAccess.getInstance().getPSR(31);
        print("jm:psr31:" + Integer.toHexString(psr31));
        LocatorFactory lf = LocatorFactory.getInstance();
        SIManager sim = SIManager.createInstance();
        Locator t0 = lf.createLocator("bd://0");
        Service svc = sim.getService(t0);
        Title title = (Title) svc;
        PlayList[] pls = title.getPlayLists();
        StringBuilder sb = new StringBuilder("jm:title0:");
        for (int i = 0; i < pls.length; i++) {
            sb.append(pls[i].getId()).append(",");
        }
        print(sb.toString());
        for (int t = 1; t <= 5; t++) {
            Service x = sim.getService(lf.createLocator("bd://" + t));
            Title xt = (Title) x;
            print("jm:extra" + t + ":" + xt.getPlayLists()[0].getId());
        }
        int plId = pls[0].getId();
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:" + plId));
        p.addControllerListener(this);
        p.prefetch();
        p.realize();
        p.start();
        awaitStart();
        print("jm:state=" + p.getState());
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
        if (event instanceof PrefetchCompleteEvent) {
            print("jm:evt:PrefetchCompleteEvent");
        } else if (event instanceof RealizeCompleteEvent) {
            print("jm:evt:RealizeCompleteEvent");
        } else if (event instanceof StartEvent) {
            print("jm:evt:StartEvent");
            sawStart();
        } else if (event instanceof RateChangeEvent) {
            print("jm:evt:RateChangeEvent");
        } else if (event instanceof EndOfMediaEvent) {
            // EndOfMediaEvent extends StopEvent, so test for it first.
            print("jm:evt:EndOfMediaEvent");
        } else if (event instanceof StopEvent) {
            print("jm:evt:StopEvent");
        }
    }
}