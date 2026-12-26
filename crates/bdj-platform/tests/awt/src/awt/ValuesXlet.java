package awt;

import java.io.File;
import java.security.Permission;
import java.util.Date;
import javax.tv.media.MediaSelectPermission;
import javax.tv.service.ReadPermission;
import javax.tv.service.selection.SelectPermission;
import javax.tv.service.selection.ServiceContextPermission;
import javax.tv.util.*;
import javax.tv.xlet.*;
import org.bluray.net.BDLocator;
import org.bluray.ui.event.HRcEvent;
import org.bluray.vfs.VFSPermission;
import org.blurayx.s3d.ti.StereoscopicCodingType;
import org.blurayx.s3d.ui.*;
import org.blurayx.uhd.ui.*;
import org.dvb.application.AppsControlPermission;
import org.dvb.io.persistent.*;
import org.dvb.media.SubtitleAvailableEvent;
import org.dvb.user.UserPreferencePermission;
import org.havi.ui.*;

/** Small value classes: what they hold and how they compare. */
public class ValuesXlet implements Xlet {
    static synchronized void log(String s) { System.out.println(s); }

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            permissions();
            attributes();
            stereo();
            timer();
            log("source " + new SubtitleAvailableEvent("player").getSource());
            log("popup " + HRcEvent.VK_POPUP_MENU + " " + Class.forName("org.bluray.ui.event.HRcEvent").getName());
        } catch (Throwable t) {
            log("failed " + t);
            t.printStackTrace();
        }
        log("ready");
    }

    private static void implied(String name, Permission a, Permission b) {
        log(name + " " + a.implies(b) + " " + b.implies(a) + " " + a.equals(b) + " " + b.getActions());
    }

    private static void permissions() throws Exception {
        BDLocator title = new BDLocator("bd://1");
        implied("read", new ReadPermission("*", ""), new ReadPermission(title));
        implied("media", new MediaSelectPermission("*", ""), new MediaSelectPermission(title));
        implied("select", new SelectPermission("*", "*"), new SelectPermission(title, "own"));
        implied("context", new ServiceContextPermission("access", "*"), new ServiceContextPermission("access", "own"));
        implied("vfs", new VFSPermission("a"), new VFSPermission("b", "c"));
        implied("apps", new AppsControlPermission(), new AppsControlPermission("a", "b"));
        implied("prefs", new UserPreferencePermission("*"), new UserPreferencePermission("read"));
    }

    private static void attributes() throws Exception {
        File file = new File("/none");
        FileAttributes a = FileAttributes.getFileAttributes(file);
        log("fresh " + a);
        a.setPriority(FileAttributes.PRIORITY_HIGH);
        a.setExpirationDate(new Date(5));
        a.getPermissions().setPermissions(true, false, true, false, true, true);
        log("unset " + FileAttributes.getFileAttributes(file).getPriority());
        FileAttributes.setFileAttributes(a, file);
        FileAttributes b = FileAttributes.getFileAttributes(file);
        log("set " + b.getPriority() + " " + b.getExpirationDate().getTime() + " "
            + b.getPermissions().hasWriteApplicationAccessRight() + b.getPermissions().hasWriteWorldAccessRight());
    }

    private static void stereo() throws Exception {
        HGraphicsConfigTemplate template = new HGraphicsConfigTemplateS3D();
        template.setPreference(HScreenConfigTemplate.FLICKER_FILTERING, HScreenConfigTemplate.REQUIRED_NOT);
        log("s3d " + template.getPreferencePriority(HScreenConfigTemplate.FLICKER_FILTERING) + " "
            + S3DProperty.TWO_PLANES + " " + ColorSpaceProperty.BT2020 + " " + StereoscopicCodingType.MPEG4_MVC_VIDEO);
        try {
            new HGraphicsConfigurationS3D().setOffsetValue(1);
        } catch (HConfigurationException e) {
            log("offset refused");
        }
    }

    private static void timer() throws Exception {
        TVTimerSpec spec = new TVTimerSpec();
        spec.setDelayTime(1);
        spec.addTVTimerWentOffListener(new TVTimerWentOffListener() {
            public void timerWentOff(TVTimerWentOffEvent e) {
                log("timer " + (e.getSource() instanceof TVTimer) + " " + e.getTimerSpec().isAbsolute());
            }
        });
        TVTimer.getTimer().scheduleTimerSpec(spec);
    }
}
