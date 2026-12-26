package awt;

import java.io.BufferedReader;
import java.io.File;
import java.io.InputStreamReader;
import javax.tv.service.SIManager;
import javax.tv.service.Service;
import javax.tv.service.navigation.*;
import javax.tv.xlet.*;
import org.bluray.net.BDLocator;
import org.bluray.ti.*;
import org.dvb.dsmcc.*;

/** Titles as services, what they play, and jars attached as service domains. */
public class DiscXlet implements Xlet {
    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            if (Mode.next.equals("titles")) titles();
            else domains();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private interface Attempt {
        void run() throws Exception;
    }

    private static void refused(String what, Attempt attempt) {
        try {
            attempt.run();
            log(what + " worked");
        } catch (Exception e) {
            log(what + " " + e.getClass().getName());
        }
    }

    private static void titles() throws Exception {
        final SIManager manager = SIManager.createInstance();
        ServiceIterator all = manager.filterServices(null).createServiceIterator();
        while (all.hasNext()) {
            Title t = (Title) all.nextService();
            log("service " + t.getName() + " " + t.getServiceType() + " " + t.getLocator() + " " + t.hasAutoPlayList());
        }
        ServiceList menus = manager.filterServices(new ServiceTypeFilter(TitleType.BDJ_MOVIE));
        log("movies " + menus.size());
        Title title = (Title) manager.getService(new BDLocator("bd://0"));
        PlayList list = title.getPlayLists()[0];
        PlayItem item = list.getPlayItems()[1];
        log("list " + list.getId() + " " + list.getFileName() + " " + list.getPlayItems().length + " " + item.getLocator());
        ServiceComponent[] parts = item.getComponents();
        for (int i = 0; i < parts.length; i++) {
            TitleComponent c = (TitleComponent) parts[i];
            log("part " + c.getStreamType() + " " + c.getStreamNumber() + " " + c.getCodingType() + " "
                + c.getAssociatedLanguage() + " " + c.getSubPathId() + " " + c.getService().equals(title));
        }
        refused("title 9", new Attempt() {
            public void run() throws Exception { manager.getService(new BDLocator("bd://9")); }
        });
        refused("playlist", new Attempt() {
            public void run() throws Exception { manager.getService(new BDLocator("bd://PLAYLIST:00800")); }
        });
        log("disc " + DiscManager.getDiscManager().getCurrentDisc().getId());
    }

    private static void domains() throws Exception {
        final ServiceDomain domain = new ServiceDomain();
        refused("unattached", new Attempt() {
            public void run() throws Exception { domain.detach(); }
        });
        refused("missing jar", new Attempt() {
            public void run() throws Exception { domain.attach(new BDLocator("bd://JAR:00002")); }
        });
        refused("not a jar", new Attempt() {
            public void run() throws Exception { domain.attach(new BDLocator("bd://PLAYLIST:00001")); }
        });
        refused("carousel", new Attempt() {
            public void run() throws Exception { domain.attach(new BDLocator("bd://JAR:00001"), 1); }
        });
        domain.attach(new BDLocator("bd://JAR:00001"));
        log("attached " + domain.isAttached() + " " + domain.getMountPoint());
        final DSMCCObject text = new DSMCCObject(domain.getMountPoint(), "text/hello.txt");
        text.asynchronousLoad(new AsynchronousLoadingEventListener() {
            public void receiveEvent(AsynchronousLoadingEvent e) {
                log("loaded " + (e instanceof SuccessEvent) + (e.getSource() == text));
            }
        });
        log("read " + new BufferedReader(new InputStreamReader(text.getURL().openStream())).readLine());
        log("url " + ServiceDomain.getURL(new BDLocator("bd://JAR:00001/text/hello.txt")).equals(text.getURL()));
        refused("stream", new Attempt() {
            public void run() throws Exception { new DSMCCStream(text); }
        });
        text.unload();
        refused("stream", new Attempt() {
            public void run() throws Exception { new DSMCCStream(text); }
        });
        refused("absent", new Attempt() {
            public void run() throws Exception { new DSMCCObject("/none").synchronousLoad(); }
        });
        refused("abort", new Attempt() {
            public void run() throws Exception { text.abort(); }
        });
        domain.detach();
        log("detached " + !domain.isAttached());
    }
}
