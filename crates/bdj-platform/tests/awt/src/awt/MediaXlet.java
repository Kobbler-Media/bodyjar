package awt;

import java.net.URL;
import java.util.Vector;
import javax.media.*;
import javax.media.protocol.*;
import javax.tv.xlet.*;
import org.bluray.media.*;

/** The JMF value classes and Manager's lookup of sources and players. */
public class MediaXlet implements Xlet {
    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            if (Mode.next.equals("marks")) {
                marks();
            } else {
                values();
                players();
            }
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private static class Marks implements PlaybackListener {
        private final String name;

        Marks(String name) { this.name = name; }

        public void markReached(PlaybackMarkEvent e) { log(name + " mark " + e.getMark()); }
        public void playItemReached(PlaybackPlayItemEvent e) { log(name + " item " + e.getPlayItem()); }
    }

    private static PlaybackControl control;
    private static Marks gone;

    private static void marks() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:00001"));
        control = (PlaybackControl) p.getControl("org.bluray.media.PlaybackControl");
        control.addPlaybackControlListener(new Marks("kept"));
        control.addPlaybackControlListener(gone = new Marks("gone"));
        p.start();
    }

    public static void forget() { control.removePlaybackControlListener(gone); }

    private static void values() throws Exception {
        log("time " + new Time(1.5).getNanoseconds() + " " + new Time(2500000000L).getSeconds());
        log("constants " + (Clock.RESET != null) + (Controller.LATENCY_UNKNOWN != null)
            + (Duration.DURATION_UNBOUNDED.getNanoseconds() - Duration.DURATION_UNKNOWN.getNanoseconds()));
        MediaLocator l = new MediaLocator(" http://a/b ");
        log(l.getProtocol() + "|" + l.getRemainder() + "|" + l + "|" + l.getURL().getHost());
        Object c = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:00001"));
        StopEvent stop = new DeallocateEvent((Controller) c, 1, 2, 3, null);
        log(stop.toString().replace(c.toString(), "player") + " " + stop.getTargetState());
        log(new ConnectionErrorEvent((Controller) c, "gone").toString().replace(c.toString(), "player"));
        GainChangeEvent gain = new GainChangeEvent(new Volume(), true, 1f, 0.5f);
        log("gain " + gain.getMute() + gain.getDB() + gain.getLevel() + (gain.getSource() == gain.getSourceGainControl()));
        log(ContentDescriptor.mimeTypeToPackageName("video/x-MPEG"));
        TimeBase base = Manager.getSystemTimeBase();
        long before = base.getNanoseconds();
        log("clock " + (base.getTime().getNanoseconds() >= before));
    }

    static class Volume implements GainControl {
        public void setMute(boolean b) {}
        public boolean getMute() { return false; }
        public float setDB(float f) { return f; }
        public float getDB() { return 0; }
        public float setLevel(float f) { return f; }
        public float getLevel() { return 0; }
        public void addGainChangeListener(GainChangeListener l) {}
        public void removeGainChangeListener(GainChangeListener l) {}
        public java.awt.Component getControlComponent() { return null; }
    }

    private static void refused(String url) {
        try {
            Manager.createPlayer(new MediaLocator(url));
            log(url + " plays");
        } catch (Exception e) {
            log(url + " " + e.getClass().getName());
        }
    }

    private static void players() throws Exception {
        Player p = Manager.createPlayer(new MediaLocator("bd://PLAYLIST:00001"));
        log("player " + p.getState() + " " + (p.getControls()[0].getControlComponent() == null));
        DataSource source = Manager.createDataSource(new MediaLocator("bd://SOUND:01"));
        log("source " + source.getContentType() + " " + (Manager.createPlayer(source) != null));
        refused("bd://JAR:00001");
        refused("nothing://x");
        Vector prefixes = new Vector();
        prefixes.addElement("fx");
        PackageManager.setContentPrefixList(prefixes);
        log("before " + Manager.getHandlerClassList("video/mpeg"));
        PackageManager.commitContentPrefixList();
        log("after " + Manager.getHandlerClassList("video/x-mpeg"));
        log("sources " + Manager.getClassList("http", prefixes, "protocol", "DataSource"));
    }
}
