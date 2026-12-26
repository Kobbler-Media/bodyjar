package fx;

import java.awt.Component;
import java.awt.EventQueue;
import java.awt.event.KeyAdapter;
import java.awt.event.KeyEvent;
import java.lang.ref.WeakReference;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.util.Timer;
import java.util.TimerTask;

import javax.tv.util.TVTimer;
import javax.tv.util.TVTimerSpec;
import javax.tv.util.TVTimerWentOffEvent;
import javax.tv.util.TVTimerWentOffListener;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;

import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceProxy;
import org.davic.resources.ResourceStatusEvent;
import org.davic.resources.ResourceStatusListener;
import org.dvb.event.EventManager;
import org.dvb.event.UserEvent;
import org.dvb.event.UserEventListener;
import org.dvb.event.UserEventRepository;
import org.dvb.io.ixc.IxcRegistry;
import org.havi.ui.HScene;
import org.havi.ui.HSceneFactory;

/**
 * Hands the platform objects it keeps no reference to itself, collects garbage, and says which
 * still answer.
 */
public class KeepsXlet implements Xlet {
    public interface Named extends Remote {
        String name() throws RemoteException;
    }

    private static volatile int spun;

    private XletContext context;
    private volatile boolean collected;

    private static void print(String s) {
        System.out.println(s);
    }

    /** Prints its name the first time it is told something after the collections. */
    private abstract class Once {
        private final String name;
        private boolean told;

        Once(String name) {
            this.name = name;
        }

        synchronized void tell() {
            if (collected && !told) {
                told = true;
                print(name);
            }
        }
    }

    private static WeakReference garbage() {
        return new WeakReference(new Object());
    }

    private static void collect() {
        for (int i = 0; i < 3; i++) {
            WeakReference gone = garbage();
            while (gone.get() != null) {
                byte[] filler = new byte[1 << 16];
                for (int j = 0; j < 2000; j++) {
                    spun += filler[j];
                }
            }
        }
    }

    public void initXlet(XletContext context) {
        this.context = context;
    }

    public void startXlet() {
        try {
            final TVTimerSpec idle = new TVTimerSpec();
            listenTo(idle, "idle spec");
            repeatingSpec();
            repeatingTask();
            keys(0x193, false);
            keys(0x194, true);
            resourceStatus();
            component();
            IxcRegistry.bind(context, "named", new Named() {
                public String name() {
                    return "remote";
                }
            });
            collect();
            collected = true;
            print(((Named) IxcRegistry.lookup(context, "/7fff0001/1/named")).name());
            idle.setDelayTime(1);
            TVTimer.getTimer().scheduleTimerSpec(idle);
            EventManager.getInstance().addUserEventListener(new UserEventListener() {
                public void userEventReceived(UserEvent e) {}
            }, client(), repository(0x195));
            EventQueue.invokeLater(new Runnable() {
                public void run() {
                    print("ready");
                }
            });
        } catch (Exception e) {
            print("failed " + e);
        }
    }

    private void listenTo(TVTimerSpec spec, String name) {
        final Once once = new Once(name) {};
        spec.addTVTimerWentOffListener(new TVTimerWentOffListener() {
            public void timerWentOff(TVTimerWentOffEvent e) {
                once.tell();
            }
        });
    }

    private void repeatingSpec() throws Exception {
        TVTimerSpec spec = new TVTimerSpec();
        spec.setAbsolute(false);
        spec.setTime(20);
        spec.setRepeat(true);
        listenTo(spec, "repeating spec");
        TVTimer.getTimer().scheduleTimerSpec(spec);
    }

    private void repeatingTask() {
        final Once once = new Once("repeating task") {};
        new Timer(true).schedule(new TimerTask() {
            public void run() {
                once.tell();
            }
        }, 20, 20);
    }

    private static UserEventRepository repository(int key) {
        UserEventRepository keys = new UserEventRepository("keys " + key);
        keys.addKey(key);
        return keys;
    }

    private static ResourceClient client() {
        return new ResourceClient() {
            public boolean requestRelease(ResourceProxy proxy, Object data) {
                return true;
            }

            public void release(ResourceProxy proxy) {}

            public void notifyRelease(ResourceProxy proxy) {}
        };
    }

    private void keys(int key, boolean exclusive) {
        final Once once = new Once(exclusive ? "exclusive key" : "shared key") {};
        UserEventListener listener = new UserEventListener() {
            public void userEventReceived(UserEvent e) {
                once.tell();
            }
        };
        if (exclusive) {
            EventManager.getInstance().addUserEventListener(listener, client(), repository(key));
        } else {
            EventManager.getInstance().addUserEventListener(listener, repository(key));
        }
    }

    private void resourceStatus() {
        final Once once = new Once("resource status") {};
        EventManager.getInstance().addResourceStatusEventListener(new ResourceStatusListener() {
            public void statusChanged(ResourceStatusEvent e) {
                once.tell();
            }
        });
    }

    private void component() {
        final Once once = new Once("component key") {};
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        Component c = new Component() {};
        c.setBounds(0, 0, 10, 10);
        c.addKeyListener(new KeyAdapter() {
            public void keyPressed(KeyEvent e) {
                once.tell();
            }
        });
        scene.add(c);
        scene.setVisible(true);
        c.requestFocus();
    }

    public void pauseXlet() {}

    public void destroyXlet(boolean unconditional) {}
}
