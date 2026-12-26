package acceptance;

import java.io.BufferedInputStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.PrintStream;
import java.io.StringReader;
import java.io.StringWriter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;

// A menu-style program that runs on a JDK and on the VM; both must print the same lines.
public class MenuXlet {

    /** The jar is written here on the JDK side and sits at the same path on the test disc. */
    public static final String JAR_PATH = "/tmp/bodyjar-acceptance/00001.jar";

    public static final String MISSING_ENTRY = "/BDMV/JAR/00001.jar!/nope.bin";

    public static final int FRAME_BUTTONS = 96;

    static final String[] TITLES = { "Play", "Setup", "Scores", "Subtitles",
        "Audio", "Chapter", "Bookmark", "Info" };

    public static void main(String[] args) throws IOException {
        run();
    }

    public static void run() throws IOException {
        menuBuild();
        stringsSection();
        streamsSection();
        fileSection();
        zipSection();
        jarResolutionSection();
        System.out.println("frameWorkload " + FRAME_BUTTONS + " = "
            + frameWorkload(FRAME_BUTTONS));
    }

    static void menuBuild() {
        ArrayList<String> titles = new ArrayList<String>();
        for (int i = 0; i < 12; i++) {
            StringBuilder sb = new StringBuilder("Button-");
            if (i < 10) {
                sb.append('0');
            }
            sb.append(i);
            sb.append(':');
            sb.append(TITLES[i % TITLES.length]);
            titles.add(sb.toString());
        }
        HashMap<String, Integer> weights = new HashMap<String, Integer>();
        for (int i = 0; i < titles.size(); i++) {
            weights.put(titles.get(i), Integer.valueOf((i * 37 + 11) % 100));
        }
        long sum = 0;
        int best = -1;
        String top = null;
        for (int i = 0; i < titles.size(); i++) {
            String t = titles.get(i);
            int w = weights.get(t).intValue();
            sum += w;
            if (w > best) {
                best = w;
                top = t;
            }
        }
        StringBuilder line = new StringBuilder("menu.build n=");
        line.append(titles.size());
        line.append(" sum=").append(sum);
        line.append(" top=").append(top);
        System.out.println(line.toString());
        Collections.sort(titles);
        System.out.println("menu.sorted first=" + titles.get(0)
            + " last=" + titles.get(titles.size() - 1));
    }

    static void stringsSection() {
        String s = "BD-J Acceptance 00001";
        StringBuilder sb = new StringBuilder(s);
        sb.append('|');
        sb.append(s.substring(4, 9));
        sb.append('|');
        sb.append(s.charAt(6));
        sb.append('|');
        sb.append(s.indexOf("00"));
        sb.append('|');
        sb.append(s.lastIndexOf("0"));
        sb.append('|');
        sb.append(s.toUpperCase());
        sb.append('|');
        sb.append(s.toLowerCase());
        sb.append('|');
        sb.append(s.concat("!"));
        sb.append('|');
        sb.append(s.isEmpty());
        sb.append('|');
        sb.append(s.startsWith("BD-J"));
        sb.append('|');
        sb.append("BD-J".compareTo("BD-J"));
        sb.append('|');
        sb.append(String.valueOf(42));
        sb.append('|');
        sb.append(String.valueOf(1234567890123L));
        System.out.println("strings " + sb.toString());
    }

    static void streamsSection() throws IOException {
        ByteArrayOutputStream bos = new ByteArrayOutputStream();
        PrintStream ps = new PrintStream(bos);
        ps.println("frame-0 OK");
        ps.print(7);
        ps.println();
        ps.flush();
        byte[] printed = bos.toByteArray();
        long psum = 0;
        for (int i = 0; i < printed.length; i++) {
            psum += printed[i];
        }
        System.out.println("streams.ps bytes=" + printed.length
            + " sum=" + psum + " first=" + printed[0]);

        ByteArrayOutputStream wire = new ByteArrayOutputStream();
        DataOutputStream dos = new DataOutputStream(wire);
        dos.writeInt(-123456);
        dos.writeLong(9223372036854775807L);
        dos.writeBoolean(true);
        dos.writeChar('x');
        dos.writeUTF("menu");
        dos.flush();
        DataInputStream dis = new DataInputStream(
            new ByteArrayInputStream(wire.toByteArray()));
        System.out.println("streams.data " + dis.readInt() + " "
            + dis.readLong() + " " + dis.readBoolean() + " "
            + (int) dis.readChar() + " " + dis.readUTF());
        dis.close();

        BufferedInputStream bis = new BufferedInputStream(
            new FileInputStream(JAR_PATH));
        long bsum = 0;
        int count = 0;
        int n;
        while ((n = bis.read()) >= 0) {
            bsum += n;
            count++;
        }
        bis.close();
        System.out.println("streams.bis bytes=" + count + " sum=" + bsum);

        StringReader sr = new StringReader("row1\nrow2\n");
        StringWriter sw = new StringWriter();
        int c;
        while ((c = sr.read()) >= 0) {
            sw.write(c);
        }
        sr.close();
        System.out.println("streams.srw " + sw.toString());
    }

    static void fileSection() throws IOException {
        File j = new File(JAR_PATH);
        System.out.println("file.exists " + j.exists());
        System.out.println("file.isFile " + j.isFile());
        System.out.println("file.isDirectory " + j.isDirectory());
        System.out.println("file.name " + j.getName());
        System.out.println("file.parent " + j.getParent());
        byte[] all = readWhole(JAR_PATH);
        System.out.println("file.lengthMatches " + (j.length() == all.length));
        System.out.println("file.signature "
            + (all.length > 4 && all[0] == 'P' && all[1] == 'K'
                && all[2] == 3 && all[3] == 4));
        File missing = new File("/tmp/bodyjar-acceptance/nope.jar");
        System.out.println("file.missing.exists " + missing.exists());
        System.out.println("file.missing.isFile " + missing.isFile());
    }

    // The jar's entries are all stored uncompressed with no data descriptor.

    static void zipSection() throws IOException {
        byte[] all = readWhole(JAR_PATH);
        StringBuilder sb = new StringBuilder("zip");
        int off = 0;
        int entries = 0;
        boolean ok = true;
        while (off + 30 <= all.length && all[off] == 'P' && all[off + 1] == 'K'
                && all[off + 2] == 3 && all[off + 3] == 4) {
            int flags = le16(all, off + 6);
            int method = le16(all, off + 8);
            int csize = le32(all, off + 18);
            int usize = le32(all, off + 22);
            int nlen = le16(all, off + 26);
            int elen = le16(all, off + 28);
            if (method != 0 || (flags & 8) != 0
                    || off + 30 + nlen + elen + csize > all.length) {
                ok = false;
                break;
            }
            int dataStart = off + 30 + nlen + elen;
            StringBuilder name = new StringBuilder();
            for (int k = 0; k < nlen; k++) {
                name.append((char) all[off + 30 + k]);
            }
            long esum = 0;
            for (int k = 0; k < usize; k++) {
                esum += all[dataStart + k];
            }
            sb.append(' ').append(name.toString()).append('=')
              .append(usize).append(':').append(esum);
            entries++;
            off = dataStart + csize;
        }
        sb.append(" entries=").append(entries).append(" ok=").append(ok);
        System.out.println(sb.toString());
    }

    static void jarResolutionSection() throws IOException {
        String shape;
        try {
            byte[] all = readWhole(MISSING_ENTRY);
            shape = "NO-FAULT len=" + all.length;
        } catch (FileNotFoundException e) {
            shape = e.getClass().getName();
        }
        System.out.println("jarResolution " + shape);
    }

    public static long frameWorkload(int buttons) {
        HashMap<String, Integer> tally = new HashMap<String, Integer>();
        ArrayList<String> labels = new ArrayList<String>();
        long acc = 0;
        for (int i = 0; i < buttons; i++) {
            StringBuilder sb = new StringBuilder("btn-");
            sb.append(i);
            sb.append('-');
            sb.append(TITLES[i % TITLES.length]);
            String label = sb.toString();
            labels.add(label);
            Integer w = tally.get(label);
            int v = (w == null ? 0 : w.intValue()) + (i * 31 + 7) % 97;
            tally.put(label, Integer.valueOf(v));
            acc += v * 3L + label.length();
        }
        for (int i = 0; i < labels.size(); i++) {
            acc += tally.get(labels.get(i)).intValue();
        }
        return acc;
    }

    static byte[] readWhole(String path) throws IOException {
        FileInputStream in = new FileInputStream(path);
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        byte[] chunk = new byte[64];
        int n;
        while ((n = in.read(chunk)) > 0) {
            buf.write(chunk, 0, n);
        }
        in.close();
        return buf.toByteArray();
    }

    static int le16(byte[] b, int off) {
        return (b[off] & 0xFF) | ((b[off + 1] & 0xFF) << 8);
    }

    static int le32(byte[] b, int off) {
        return (b[off] & 0xFF) | ((b[off + 1] & 0xFF) << 8)
            | ((b[off + 2] & 0xFF) << 16) | ((b[off + 3] & 0xFF) << 24);
    }
}