package playback;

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

import org.bluray.media.AngleControl;
import org.bluray.media.InvalidAngleException;
import org.bluray.system.RegisterAccess;
import org.bluray.ti.selection.TitleContext;

/** Stream, angle, rate, sound and title selection modes, picked by the launch argument. */
public class StreamXlet implements Xlet, ControllerListener {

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
            if ("streams".equals(mode)) {
                streams();
            } else if ("angle".equals(mode)) {
                angle();
            } else if ("rate".equals(mode)) {
                rate();
            } else if ("sound".equals(mode)) {
                sound();
            } else if ("disc".equals(mode)) {
                disc();
            } else {
                print("unknown-mode:" + mode);
            }
        } catch (InvalidAngleException e) {
            print("caught:InvalidAngleException");
        } catch (Exception e) {
            print("caught:runtime");
        }
        print("done");
    }

    private void streams() throws Exception {
        RegisterAccess ra = RegisterAccess.getInstance();
        ra.setPSR(1, 3);
        ra.setPSR(1, 3);
        ra.setPSR(2, 2);
        ra.setPSR(14, 1);
        ra.setPSR(14, 1);
        print("regs:" + ra.getPSR(1) + "," + ra.getPSR(2) + "," + ra.getPSR(14));
    }

    private void angle() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:800"));
        p.addControllerListener(this);
        p.start();
        AngleControl ac = (AngleControl) p.getControl("org.bluray.media.AngleControl");
        print("angle0=" + ac.getCurrentAngle());
        ac.selectAngle(2);
        print("angle2=" + ac.getCurrentAngle());
        for (int wrong = 0; wrong <= 10; wrong += 10) {
            try {
                ac.selectAngle(wrong);
                print("after" + wrong + "=accepted");
            } catch (InvalidAngleException e) {
                print("after" + wrong + "=" + ac.getCurrentAngle());
            }
        }
        ac.selectAngle(1);
        print("angle1=" + ac.getCurrentAngle());
    }

    private void rate() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:800"));
        p.addControllerListener(this);
        p.start();
        p.setRate(2.0f);
        print("rate2");
    }

    private void sound() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://SOUND:1F"));
        p.addControllerListener(this);
        p.start();
        print("sound-started");
    }

    private void disc() throws Exception {
        ServiceContext sc = ServiceContextFactory.getInstance()
                .getServiceContext(null);
        TitleContext tc = (TitleContext) sc;
        tc.select(new Locator[] {
            LocatorFactory.getInstance().createLocator("bd://0"),
        });
        print("sel:0");
        for (int i = 1; i <= 5; i++) {
            tc.select(new Locator[] {
                LocatorFactory.getInstance().createLocator("bd://" + i),
            });
            print("sel:" + i);
        }
    }

    public void controllerUpdate(ControllerEvent event) {
        if (event instanceof StartEvent) {
            print("evt:StartEvent");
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
}