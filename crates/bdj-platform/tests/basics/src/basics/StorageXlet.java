package basics;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.bluray.storage.DataAreaInfo;
import org.bluray.storage.StorageManager;
import org.bluray.vfs.VirtualFileSystem;
import org.dvb.io.persistent.FileAccessPermissions;
import org.dvb.io.persistent.FileAttributes;
import org.dvb.user.GeneralPreference;

/** Storage, permission and preference modes, picked by the launch argument. */
public class StorageXlet implements Xlet {
    private XletContext ctx;

    public static void print(String s) {
        System.out.println(s);
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        ctx = context;
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
    }

    public void pauseXlet() {
    }

    public void startXlet() throws XletStateChangeException {
        String[] args = (String[]) ctx.getXletProperty(XletContext.ARGS);
        String mode = (args != null && args.length > 0) ? args[0] : "";
        print("start");
        try {
            if ("local".equals(mode)) {
                local();
            } else if ("persistent".equals(mode)) {
                persistent();
            } else if ("permissions".equals(mode)) {
                permissions();
            } else if ("prefs".equals(mode)) {
                prefs();
            } else if ("policy".equals(mode)) {
                policy();
            } else if ("vfs".equals(mode)) {
                vfs();
            } else if ("storage".equals(mode)) {
                storage();
            } else {
                print("unknown-mode:" + mode);
            }
        } catch (IOException e) {
            print("caught:io");
        } catch (RuntimeException e) {
            print("caught:runtime");
        }
        print("done");
    }

    static String join(String[] names) {
        if (names == null) {
            return "null";
        }
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < names.length; i++) {
            if (i > 0) {
                sb.append(',');
            }
            sb.append(names[i]);
        }
        return sb.toString();
    }

    static int sum(byte[] buf, int n) {
        int s = 0;
        for (int i = 0; i < n; i++) {
            s += buf[i];
        }
        return s;
    }

    private void local() throws IOException {
        print("local-root:" + StorageManager.getLocalStoragePath());
        FileOutputStream fos = new FileOutputStream("/LOCAL/note.txt");
        fos.write(new byte[] { 1, 2, 3 });
        fos.close();
        print("local-exists:" + new File("/LOCAL/note.txt").exists());
        FileInputStream fis = new FileInputStream("/LOCAL/note.txt");
        byte[] buf = new byte[16];
        int n = fis.read(buf);
        fis.close();
        print("local-read:" + n + ":" + sum(buf, n));
        print("local-list:" + join(new File("/LOCAL").list()));
        print("local-delete:" + new File("/LOCAL/note.txt").delete());
        print("local-gone:" + new File("/LOCAL/note.txt").exists());
        FileInputStream dfis = new FileInputStream("/BDMV/index.bdmv");
        byte[] dbuf = new byte[64];
        int dn = dfis.read(dbuf);
        dfis.close();
        print("disc-read:" + dn + ":" + sum(dbuf, dn));
        print("disc-delete:" + new File("/BDMV/index.bdmv").delete());
        FileOutputStream sfos = new FileOutputStream("/BDMV/extra.txt");
        sfos.close();
        print("shadow-list:" + join(new File("/BDMV").list()));
        FileOutputStream wfos = new FileOutputStream("/BDMV/index.bdmv");
        wfos.write(new byte[] { 7, 7 });
        wfos.close();
        FileInputStream sfis = new FileInputStream("/BDMV/index.bdmv");
        byte[] sbuf = new byte[16];
        int sn = sfis.read(sbuf);
        sfis.close();
        print("shadow-read:" + sn + ":" + sum(sbuf, sn));
        print("shadow-delete:" + new File("/BDMV/index.bdmv").delete());
        FileInputStream dfis2 = new FileInputStream("/BDMV/index.bdmv");
        byte[] fbuf = new byte[16];
        int fn = dfis2.read(fbuf);
        dfis2.close();
        print("shadow-fallback:" + fn + ":" + sum(fbuf, fn));
    }

    private void persistent() throws IOException {
        org.dvb.io.persistent.File pf =
            new org.dvb.io.persistent.File("data.bin");
        print("persist-path:" + pf.getPath());
        FileOutputStream fos = new FileOutputStream(pf);
        fos.write(new byte[] { 9, 8, 7 });
        fos.close();
        print("persist-exists:" + pf.exists());
        print("persist-len:" + pf.length());
        FileInputStream fis = new FileInputStream(pf);
        byte[] buf = new byte[16];
        int n = fis.read(buf);
        fis.close();
        print("persist-read:" + n + ":" + sum(buf, n));
        org.dvb.io.persistent.File nested =
            new org.dvb.io.persistent.File("sub/dir/x.bin");
        print("persist-nested-path:" + nested.getPath());
        FileOutputStream nfos = new FileOutputStream(nested);
        nfos.write(new byte[] { 5 });
        nfos.close();
        print("persist-nested-exists:" + nested.exists());
        print("persist-delete:" + pf.delete());
        print("persist-delete-nested:" + nested.delete());
        print("persist-gone:" + pf.exists());
    }

    private void permissions() {
        FileAccessPermissions p =
            new FileAccessPermissions(true, false, false, true, false, false);
        print("perm-rw:" + p.hasReadWorldAccessRight());
        print("perm-ww:" + p.hasWriteWorldAccessRight());
        print("perm-ro:" + p.hasReadOrganisationAccessRight());
        print("perm-wo:" + p.hasWriteOrganisationAccessRight());
        print("perm-ra:" + p.hasReadApplicationAccessRight());
        print("perm-wa:" + p.hasWriteApplicationAccessRight());
        p.setPermissions(false, true, true, false, false, true);
        print("perm2-ww:" + p.hasWriteWorldAccessRight());
        print("perm2-ro:" + p.hasReadOrganisationAccessRight());
        print("perm2-wa:" + p.hasWriteApplicationAccessRight());
        FileAttributes fa;
        try {
            fa = FileAttributes.getFileAttributes(new File("/none"));
        } catch (IOException e) {
            print("attr-ioe");
            return;
        }
        print("attr-prio:" + fa.getPriority());
        fa.setPriority(FileAttributes.PRIORITY_HIGH);
        print("attr-prio2:" + fa.getPriority());
        print("attr-perms0:" + (fa.getPermissions() == null));
        fa.setPermissions(p);
        print("attr-perms1:" + (fa.getPermissions() != null));
        print("attr-perms-rw:" + fa.getPermissions().hasReadWorldAccessRight());
    }

    private void prefs() {
        GeneralPreference ul = new GeneralPreference("User Language");
        print("pref-name:" + ul.getName());
        print("pref-hasvalue:" + ul.hasValue());
        print("pref-userlang:" + ul.getMostFavourite());
        print("pref-favs-len:" + ul.getFavourites().length);
        print("pref-country:" + new GeneralPreference("Country Code").getMostFavourite());
        print("pref-parental:" + new GeneralPreference("Parental Rating").getMostFavourite());
        GeneralPreference un = new GeneralPreference("User Name");
        print("pref-username-hasvalue:" + un.hasValue());
        print("pref-username:" + un.getMostFavourite());
        try {
            new GeneralPreference("Bogus");
            print("pref-bogus:no-throw");
        } catch (IllegalArgumentException e) {
            print("pref-bogus:iae");
        }
    }

    private void policy() {
        try {
            new org.dvb.io.persistent.File("../escape");
            print("policy-escape:no-throw");
        } catch (IllegalArgumentException e) {
            print("policy-escape:iae");
        }
        try {
            new org.dvb.io.persistent.File("/absolute");
            print("policy-absolute:no-throw");
        } catch (IllegalArgumentException e) {
            print("policy-absolute:iae");
        }
        try {
            new org.dvb.io.persistent.File("");
            print("policy-empty:no-throw");
        } catch (IllegalArgumentException e) {
            print("policy-empty:iae");
        }
        org.dvb.io.persistent.File ok =
            new org.dvb.io.persistent.File("a/./b.bin");
        print("policy-clean:" + ok.getPath());
    }

    private void vfs() throws IOException {
        VirtualFileSystem vfs = VirtualFileSystem.getInstance();
        int rc = vfs.cacheBdRomFile("BDMV/index.bdmv", "/LOCAL/cache/index.bdmv");
        print("vfs-cache-rc:" + rc);
        FileInputStream fis = new FileInputStream("/LOCAL/cache/index.bdmv");
        byte[] buf = new byte[64];
        int n = fis.read(buf);
        fis.close();
        print("vfs-cache-read:" + n + ":" + sum(buf, n));
        print("vfs-cache-missing:" + vfs.cacheBdRomFile("BDMV/nope.bdmv", "/LOCAL/cache/nope.bdmv"));
        print("vfs-cache-empty:" + vfs.cacheBdRomFile("BDMV/index.bdmv", ""));
        print("vfs-cache-empty-rel:" + vfs.cacheBdRomFile("", "/LOCAL/cache/x.bin"));
        print("vfs-list-rom:" + join(vfs.listBdFiles("/BDMV", true)));
        FileOutputStream sfos = new FileOutputStream("/BDMV/extra.txt");
        sfos.close();
        print("vfs-list-merged:" + join(vfs.listBdFiles("/BDMV", false)));
        print("vfs-list-missing:" + join(vfs.listBdFiles("/NOSUCH", false)));
        print("vfs-vp:" + vfs.setVirtualPackage("/LOCAL/vp", true));
    }

    private void storage() {
        StorageManager sm = StorageManager.getInstance();
        print("storage-instance:" + (sm != null));
        print("storage-local:" + StorageManager.getLocalStoragePath());
        print("storage-persistent:" + StorageManager.getPersistentStoragePath());
        DataAreaInfo dai = sm.getPersistentDataAreaInfo();
        print("storage-total:" + dai.getTotalSpace());
        print("storage-free:" + dai.getFreeSpace());
        DataAreaInfo bu = sm.getBindingunitDataAreaInfo();
        print("storage-bu-total:" + bu.getTotalSpace());
    }
}