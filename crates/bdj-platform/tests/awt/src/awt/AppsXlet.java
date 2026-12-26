package awt;

import java.util.Enumeration;
import javax.tv.xlet.*;
import org.bluray.net.BDLocator;
import org.bluray.vfs.*;
import org.dvb.application.*;
import org.dvb.user.*;

/** The application table, the player's settings and the clip manager. */
public class AppsXlet implements Xlet {
    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            if (Mode.next.equals("settings")) settings();
            else if (Mode.next.equals("clips")) clips();
            else if (Mode.next.equals("locators")) locators();
            else apps();
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    static String join(String[] all) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) out.append(i > 0 ? "+" : "").append(all[i]);
        return out.toString();
    }

    private static int count(Enumeration e) {
        int n = 0;
        for (; e.hasMoreElements(); e.nextElement()) n++;
        return n;
    }

    private static void apps() throws Exception {
        AppsDatabase db = AppsDatabase.getAppsDatabase();
        Enumeration all = db.getAppAttributes(new CurrentServiceFilter());
        AppAttributes a = (AppAttributes) all.nextElement();
        log("more " + all.hasMoreElements());
        log("id " + a.getIdentifier() + " " + a.getType() + " " + a.getPriority());
        log("name " + a.getName() + "," + a.getName("fra") + "," + a.getNames().length);
        try {
            a.getName("deu");
        } catch (Exception e) {
            log(e.getClass().getName());
        }
        log("profiles " + join(a.getProfiles()));
        int[] v = a.getVersions("mhp.profile.interactive_broadcast");
        log("version " + v[0] + "." + v[1] + "." + v[2]);
        try {
            a.getVersions("other");
        } catch (Exception e) {
            log(e.getClass().getName());
        }
        log("flags " + a.isStartable() + a.isVisible() + a.getIsServiceBound()
            + ((org.bluray.application.AppAttributes) a).isDiscBound());
        log("base " + a.getProperty("dvb.j.location.base") + " "
            + join((String[]) a.getProperty("dvb.j.location.cpath.extension")) + " " + a.getProperty("x"));
        AppIcon icon = a.getAppIcon();
        log("icon " + icon.getLocator() + " " + icon.getIconFlags());
        log("stranger " + db.getAppAttributes(new AppID(9, 9)));
        log("running " + count(db.getAppIDs(new RunningApplicationsFilter())));
    }

    private static String read(String name) {
        GeneralPreference p = new GeneralPreference(name);
        UserPreferenceManager.getInstance().read(p);
        return p.toString();
    }

    private static void settings() throws Exception {
        log("fresh " + new GeneralPreference("User Language").hasValue());
        String[] names = {"User Language", "User Language Audio", "User Language Subtitles",
            "Country Code", "Parental Rating", "User Name"};
        for (int i = 0; i < names.length; i++) log(read(names[i]));
        UserPreferenceManager m = UserPreferenceManager.getInstance();
        m.addUserPreferenceChangeListener(new UserPreferenceChangeListener() {
            public void receiveUserPreferenceChangeEvent(UserPreferenceChangeEvent e) {
                log("changed " + e.getName());
            }
        });
        GeneralPreference p = new GeneralPreference("User Language");
        p.add(new String[] {"fra", "eng", "deu"});
        p.setMostFavourite("deu");
        p.add(99, "ita");
        m.write(p);
        log(read("User Language") + p.getPosition("eng"));
        m.read(p, new Facility("User Language", new String[] {"eng", "fra"}));
        log("supported " + join(p.getFavourites()));
        try {
            new GeneralPreference("Bogus");
        } catch (IllegalArgumentException e) {
            log("bogus");
        }
    }

    private static void locate(String url) {
        try {
            BDLocator l = new BDLocator(url);
            log(l + " " + l.getDiscId() + "," + l.getTitleNumber() + "," + l.getPlayListId() + ","
                + l.getPlayItemId() + "," + l.getMarkId() + "," + l.getJarFileId() + ","
                + l.getPathSegments() + "," + l.getSoundId() + " " + join(l.getComponentTags()));
        } catch (Exception e) {
            log(url + " " + e.getClass().getName());
        }
    }

    private static void locators() throws Exception {
        String[] urls = {
            "bd://1a", "bd://0123456789abcdef0123456789ABCDEF.2.PLAYLIST:00010.ITEM:00003.MARK:00004",
            "bd://PLAYLIST:00010.A1:2&P:3", "bd://JAR:00002/a/b.png", "bd://SOUND:7f", "bd://SOUND:80",
            "bd://", "bd://2.", "bd://PLAYLIST:02000", "bd://PLAYLIST:00001.X:1", "dvb://1",
        };
        for (int i = 0; i < urls.length; i++) locate(urls[i]);
        BDLocator l = new BDLocator(null, 26, 10, -1, 5, new String[] {"P:3", "V1:1"});
        log(l.toExternalForm());
        l.setPlayItemId(7);
        l.setMarkId(-1);
        log(l.toExternalForm());
        log(new BDLocator(null, -1, 3, -1).toExternalForm());
        log("same " + l.equals(new BDLocator(l.toExternalForm())));
    }

    private static void clips() throws Exception {
        VFSManager m = VFSManager.getInstance();
        log("clips " + m.isEnabledClip("00001") + m.isEnabledClip("00002") + m.disableClip("00001.m2ts")
            + " " + m.getDisabledClipIDs().length + " " + (m.getState() == VFSManager.STABLE));
        try {
            m.requestUpdating("a.xml", "a.sf", false);
        } catch (Exception e) {
            log(e.getClass().getName());
        }
    }
}
