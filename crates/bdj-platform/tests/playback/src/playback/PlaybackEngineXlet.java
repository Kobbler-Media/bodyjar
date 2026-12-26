package playback;

import javax.media.Control;
import javax.media.ControllerEvent;
import javax.media.ControllerListener;
import javax.media.EndOfMediaEvent;
import javax.media.Manager;
import javax.media.MediaLocator;
import javax.media.Player;
import javax.media.StartEvent;
import javax.media.StopEvent;
import javax.tv.locator.Locator;
import javax.tv.locator.LocatorFactory;
import javax.tv.service.selection.ServiceContext;
import javax.tv.service.selection.ServiceContextFactory;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.media.PlaybackControl;
import org.bluray.media.PlaybackListener;
import org.bluray.media.PlaybackMarkEvent;
import org.bluray.media.PlaybackPlayItemEvent;
import org.bluray.media.PlayListChangeControl;
import org.bluray.net.BDLocator;
import org.bluray.ti.selection.TitleContext;

/** Starts playback, or selects a title, and prints what the player reports. */
public class PlaybackEngineXlet implements Xlet, ControllerListener, PlaybackListener {

    private XletContext ctx;
    private Player first;
    private Player second;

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
            if ("engine".equals(mode)) {
                engine();
            } else if ("stopctx".equals(mode)) {
                stopctx();
            } else if ("eopfanout".equals(mode)) {
                eopfanout();
            } else if ("plccstart".equals(mode)) {
                plccstart();
            } else {
                print("unknown-mode:" + mode);
            }
        } catch (Exception e) {
            print("caught:runtime");
        }
        print("done");
    }

    private void engine() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:800"));
        p.addControllerListener(this);
        ((PlaybackControl) p.getControl("org.bluray.media.PlaybackControl")).addPlaybackControlListener(this);
        p.start();
        awaitStart();
        print("state=" + p.getState());
    }

    private void eopfanout() throws Exception {
        first = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:800"));
        first.addControllerListener(this);
        first.start();
        second = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:250"));
        second.addControllerListener(this);
        second.start();
        second.setRate(1.0f);
        print("states=" + first.getState() + "," + second.getState());
    }

    private void plccstart() throws Exception {
        try {
            first = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:800"));
            first.addControllerListener(this);
            select(first, 800);
            first.start();

            second = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:250"));
            second.addControllerListener(this);
            second.prefetch();
            select(second, 250);
            second.start();
            second.setRate(1.0f);

            second.stop();
            select(second, 800); // The locator must move too, or start would revive 250.
            second.start();
            print("states=" + first.getState() + "," + second.getState());
        } catch (Exception e) {
            print("caught:plcc:" + e.getClass().getName());
        }
    }

    private void select(Player player, int playlist) throws Exception {
        Control[] controls = player.getControls();
        for (int i = 0; i < controls.length; i++) {
            if (controls[i] instanceof PlayListChangeControl) {
                ((PlayListChangeControl) controls[i]).selectPlayList(
                        new BDLocator("bd://PLAYLIST:" + playlist));
                return;
            }
        }
        throw new RuntimeException("no PlayListChangeControl");
    }

    private void stopctx() throws Exception {
        ServiceContext sc = ServiceContextFactory.getInstance()
                .getServiceContext(null);
        print("tc:" + (sc instanceof TitleContext ? "TitleContext" : "?"));
        TitleContext tc = (TitleContext) sc;
        tc.select(new Locator[] {
            LocatorFactory.getInstance().createLocator("bd://0"),
        });
        print("selected");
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
        if (event instanceof StartEvent) {
            print("evt:StartEvent");
            sawStart();
        } else if (event instanceof EndOfMediaEvent) {
            print("evt:EndOfMediaEvent");
        } else if (event instanceof StopEvent) {
            print("evt:StopEvent");
        } else if (event instanceof javax.media.RateChangeEvent) {
            print("evt:RateChangeEvent");
        } else {
            print("evt:other");
        }
    }

    public void markReached(PlaybackMarkEvent event) {
        print("mark:" + event.getMark());
    }

    public void playItemReached(PlaybackPlayItemEvent event) {
        print("playitem:" + event.getPlayItem());
    }
}