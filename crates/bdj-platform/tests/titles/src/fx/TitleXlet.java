package fx;

import java.awt.Container;
import java.util.Timer;
import java.util.TimerTask;

import javax.media.Manager;
import javax.media.MediaLocator;
import javax.media.Player;
import javax.tv.service.SIManager;
import javax.tv.service.selection.NormalContentEvent;
import javax.tv.service.selection.PresentationTerminatedEvent;
import javax.tv.service.selection.SelectionFailedEvent;
import javax.tv.service.selection.ServiceContextEvent;
import javax.tv.service.selection.ServiceContextFactory;
import javax.tv.service.selection.ServiceContextListener;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;

import org.bluray.bdplus.Status;
import org.bluray.bdplus.StatusListener;
import org.bluray.net.BDLocator;
import org.bluray.ti.Title;
import org.bluray.ti.selection.TitleContext;
import org.dvb.event.EventManager;
import org.dvb.event.UserEvent;
import org.dvb.event.UserEventListener;
import org.dvb.event.UserEventRepository;
import org.havi.ui.HScene;
import org.havi.ui.HSceneFactory;

/** args[0] names the app; every further argument is one behaviour. */
public class TitleXlet implements Xlet, ServiceContextListener {
    private static Object kept;

    private String name;
    private String[] args;
    private boolean started;

    private void print(String s) {
        System.out.println(name + ":" + s);
    }

    private boolean has(String behaviour) {
        for (int i = 1; i < args.length; i++) {
            if (args[i].equals(behaviour)) {
                return true;
            }
        }
        return false;
    }

    public void initXlet(XletContext context) {
        args = (String[]) context.getXletProperty("javax.tv.xlet.args");
        name = args[0];
        print("init");
        if (has("throw-in-init")) {
            throw new RuntimeException("init refused");
        }
    }

    public void startXlet() {
        print("start");
        if (started) {
            return;
        }
        started = true;
        if (has("listen")) {
            titles().addListener(this);
        }
        if (has("hold-everything")) {
            holdEverything();
        }
        for (int i = 1; i < args.length; i++) {
            final int at = args[i].indexOf('=');
            if (at < 0) {
                continue;
            }
            final String how = args[i].substring(0, at);
            final String target = args[i].substring(at + 1);
            if (how.equals("start-here")) {
                go(target);
                continue;
            }
            new Thread("jump") {
                public void run() {
                    if (how.equals("select")) {
                        titles().select(title(target));
                    } else if (how.equals("start-twice")) {
                        go(target.substring(0, 1));
                        go(target.substring(1));
                    } else {
                        go(target);
                    }
                    print("returned");
                }
            }.start();
        }
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) {
        print("destroy");
        while (has("never-destroyed")) {
            try {
                Thread.sleep(50);
            } catch (InterruptedException e) {
            }
        }
        if (has("throw-in-destroy")) {
            throw new RuntimeException("destroy refused");
        }
    }

    public void receiveServiceContextEvent(ServiceContextEvent e) {
        String what = "event";
        if (e instanceof NormalContentEvent) {
            what = "normal";
        } else if (e instanceof SelectionFailedEvent) {
            what = "failed " + ((SelectionFailedEvent) e).getReason();
        } else if (e instanceof PresentationTerminatedEvent) {
            what = "terminated " + ((PresentationTerminatedEvent) e).getReason();
        }
        print(what + " " + (e.getServiceContext() == titles()));
    }

    private void go(String target) {
        titles().start(title(target), true);
    }

    private static TitleContext titles() {
        return (TitleContext) ServiceContextFactory.getInstance().getServiceContext(null);
    }

    private static Title title(String number) {
        try {
            return (Title) SIManager.createInstance().getService(new BDLocator("bd://" + number));
        } catch (Exception e) {
            throw new IllegalArgumentException(e.toString());
        }
    }

    static int spin(int n) {
        int sum = 0;
        for (int i = 0; i < n; i++) {
            sum += i;
        }
        return sum;
    }

    /** One of everything an app can leave behind. */
    private void holdEverything() {
        kept = this;
        final UserEventRepository keys = new UserEventRepository("keys");
        keys.addKey(403);
        EventManager.getInstance().addUserEventListener(new UserEventListener() {
            public void userEventReceived(UserEvent e) {
            }
        }, keys);
        Status.getInstance().addListener(new StatusListener() {
            public void receive(int data) {
            }
        });
        new Timer().schedule(new TimerTask() {
            public void run() {
            }
        }, 5, 5);
        new Thread("waits forever") {
            public void run() {
                synchronized (this) {
                    try {
                        wait();
                    } catch (InterruptedException e) {
                        print("interrupted");
                    }
                }
            }
        }.start();
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        Container box = new Container();
        box.setBounds(0, 0, 10, 10);
        scene.add(box);
        scene.setVisible(true);
        try {
            Player player = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:1"));
            player.start();
        } catch (Exception e) {
            print("no player: " + e);
        }
    }
}
