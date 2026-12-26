package fx;

import java.awt.Color;
import java.awt.Component;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.Graphics;
import java.awt.Image;
import java.awt.MediaTracker;
import java.awt.Toolkit;
import java.awt.image.BufferedImage;
import java.io.Serializable;
import java.net.InetAddress;
import java.net.Socket;
import java.net.URL;
import java.rmi.NotBoundException;
import java.rmi.Remote;
import java.rmi.RemoteException;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;

import org.dvb.io.ixc.IxcRegistry;
import org.havi.ui.HScene;
import org.havi.ui.HSceneFactory;
import org.havi.ui.HScreen;

/**
 * What shipped discs do that a player has to live with: args[0] names the app, args[1] the habit.
 */
public class HabitXlet implements Xlet {
    public interface Counter extends Remote {
        int next() throws RemoteException;

        Counter itself() throws RemoteException;

        Tally add(Tally tally) throws RemoteException;

        int ask(Counter other) throws RemoteException;

        void refuse() throws RemoteException, Refusal;

        void leave() throws RemoteException;
    }

    public static class Tally implements Serializable {
        int total;

        Tally(int total) {
            this.total = total;
        }
    }

    public static class Refusal extends Exception {
        Refusal(String reason) {
            super(reason);
        }
    }

    private static class Counts implements Counter {
        private final XletContext owner;
        private int value;

        Counts(XletContext owner, int value) {
            this.owner = owner;
            this.value = value;
        }

        public synchronized int next() {
            return ++value;
        }

        public Counter itself() {
            return this;
        }

        public Tally add(Tally tally) {
            tally.total += 10;
            return tally;
        }

        public int ask(Counter other) throws RemoteException {
            return other.next();
        }

        public void refuse() throws Refusal {
            throw new Refusal("not today");
        }

        public void leave() {
            owner.notifyDestroyed();
        }
    }

    private static HabitXlet hoard;

    private XletContext context;
    private BufferedImage buffer;
    private String name;
    private String habit;

    private void print(String s) {
        System.out.println(name + ":" + s);
    }

    public void initXlet(XletContext context) {
        this.context = context;
        String[] args = (String[]) context.getXletProperty(XletContext.ARGS);
        name = args[0];
        habit = args.length > 1 ? args[1] : "";
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean unconditional) {
        print("destroy");
    }

    public void startXlet() {
        print("start");
        if (habit.equals("exits")) {
            exits();
        } else if (habit.equals("never-returns")) {
            while (true) {
                Thread.yield();
            }
        } else if (habit.equals("throws")) {
            throw new IllegalStateException("start refused");
        } else if (habit.equals("throws-in-paint")) {
            paintsBadly();
        } else if (habit.equals("binds")) {
            binds();
        } else if (habit.equals("looks-up")) {
            looksUp();
        } else if (habit.equals("trades")) {
            trades();
        } else if (habit.equals("outlives")) {
            outlives(false);
        } else if (habit.equals("sees-off")) {
            outlives(true);
        } else if (habit.equals("hoards")) {
            hoards();
        } else if (habit.equals("goes-online")) {
            goesOnline();
        } else if (habit.equals("looks-at-screen")) {
            looksAtScreen();
        }
        print("ready");
    }

    private void looksAtScreen() {
        Dimension size = HScreen.getDefaultHScreen().getDefaultHGraphicsDevice().getCurrentConfiguration()
                .getPixelResolution();
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        String font = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB).createGraphics().getFont().getName();
        print(size.width + "x" + size.height + " " + scene.getWidth() + "x" + scene.getHeight() + " " + font);
    }

    private void exits() {
        try {
            System.exit(0);
        } catch (SecurityException e) {
            print("exit refused");
        }
        try {
            Runtime.getRuntime().exit(1);
        } catch (SecurityException e) {
            print("runtime exit refused");
        }
        context.notifyDestroyed();
    }

    private void paintsBadly() {
        HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        Component bad = new Component() {
            public void paint(Graphics g) {
                g.setColor(Color.red);
                g.fillRect(0, 0, 10, 10);
                throw new IllegalStateException("paint refused");
            }
        };
        Component good = new Component() {
            public void paint(Graphics g) {
                g.setColor(Color.green);
                g.fillRect(0, 0, 10, 10);
            }
        };
        bad.setBounds(0, 0, 10, 10);
        good.setBounds(100, 0, 10, 10);
        scene.add(bad);
        // Behind the other one, so drawn first.
        scene.add(good);
        scene.setBounds(0, 0, 1920, 1080);
        scene.setVisible(true);
        good.setLocation(200, 0);
        scene.repaint();
        Toolkit.getDefaultToolkit().sync();
    }

    private void binds() {
        try {
            IxcRegistry.bind(context, "counter", new Counts(context, 0));
        } catch (Exception e) {
            print("bind failed: " + e);
        }
    }

    private void looksUp() {
        try {
            Counter counter = (Counter) IxcRegistry.lookup(context, "/7fff0001/9/counter");
            print("counted " + counter.next() + " " + counter.next());
        } catch (Exception e) {
            print("lookup threw " + e.getClass().getName());
        }
    }

    /** Every kind of value there and back. */
    private void trades() {
        try {
            Counter counter = (Counter) IxcRegistry.lookup(context, "/7fff0001/9/counter");
            Counter own = new Counts(context, 41);
            Tally tally = new Tally(5);
            print("returned " + counter.itself().next() + " " + counter.equals(counter.itself()));
            print("added " + counter.add(tally).total + " " + tally.total);
            print("asked " + counter.ask(own) + " " + own.next());
            try {
                counter.refuse();
            } catch (Refusal e) {
                print("refused " + e.getMessage());
            }
        } catch (Exception e) {
            print("trade threw " + e);
        }
    }

    /** Holds on to another application's objects until that one has ended. */
    private void outlives(final boolean seesOff) {
        new Thread("holder") {
            public void run() {
                try {
                    Counter counter = null;
                    while (counter == null) {
                        counter = find();
                        Thread.sleep(2);
                    }
                    Counter returned = counter.itself();
                    print("holds " + counter.next() + " " + returned.next());
                    if (seesOff) {
                        counter.leave();
                    }
                    while (find() != null) {
                        Thread.sleep(2);
                    }
                    print("not bound");
                    call(counter);
                    call(returned);
                } catch (Exception e) {
                    print("holder threw " + e);
                }
            }
        }.start();
    }

    private Counter find() throws Exception {
        try {
            return (Counter) IxcRegistry.lookup(context, "/7fff0001/9/counter");
        } catch (Exception e) {
            if (e instanceof NotBoundException) {
                return null;
            }
            throw e;
        }
    }

    private void call(Counter counter) {
        try {
            print("answered " + counter.next());
        } catch (Exception e) {
            print("call threw " + e.getClass().getName());
        }
    }

    /** Pictures, buffers, a listening scene, a thread and a static reference to all of it. */
    private void hoards() {
        hoard = this;
        final HScene scene = HSceneFactory.getInstance().getDefaultHScene();
        Image picture = Toolkit.getDefaultToolkit().getImage("/bd/" + name + ".png");
        MediaTracker tracker = new MediaTracker(scene);
        tracker.addImage(picture, 0);
        try {
            tracker.waitForAll();
        } catch (InterruptedException e) {
            return;
        }
        buffer = new BufferedImage(1920, 1080, BufferedImage.TYPE_INT_ARGB);
        buffer.createGraphics().drawImage(picture, 0, 0, null);
        Component view = new Component() {
            private int frame;

            public void paint(Graphics g) {
                g.drawImage(buffer, 0, 0, null);
                g.fillRect(frame++ % 1900, 100, 20, 20);
                g.setFont(new Font("Dialog", Font.PLAIN, 24));
                g.drawString(name, 10, 40);
            }
        };
        view.setBounds(0, 0, 1920, 1080);
        scene.add(view);
        scene.setVisible(true);
        new Thread("idler") {
            public void run() {
                try {
                    while (true) {
                        Thread.sleep(20);
                        scene.repaint();
                    }
                } catch (InterruptedException e) {
                }            }
        }.start();
    }

    /** Garbage, so that what nobody holds any more is collected. */
    static int churn(int kilobytes) {
        int sum = 0;
        for (int i = 0; i < kilobytes; i++) {
            sum += new byte[1024].length;
        }
        return sum;
    }

    private void goesOnline() {
        try {
            new URL("http://bdlive.example.com/menu.xml").openStream();
        } catch (Exception e) {
            print("stream " + e.getClass().getName());
        }
        try {
            InetAddress.getByName("bdlive.example.com");
        } catch (Exception e) {
            print("name " + e.getClass().getName());
        }
        try {
            new Socket("192.0.2.1", 80);
        } catch (Exception e) {
            print("socket " + e.getClass().getName());
        }
    }
}
