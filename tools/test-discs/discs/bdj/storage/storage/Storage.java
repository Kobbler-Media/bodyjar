package storage;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStreamReader;

import org.dvb.io.persistent.FileAccessPermissions;
import org.dvb.io.persistent.FileAttributes;

import testdisc.TestXlet;

/** Reads, writes and lists the persistent and binding-unit areas; the JAR is signed and asks for file access. */
public class Storage extends TestXlet {
    protected void test() throws Exception {
        String application = context.getXletProperty("dvb.org.id") + "/" + context.getXletProperty("dvb.app.id");
        board.say("application " + application);
        area("persistent", System.getProperty("dvb.persistent.root") + "/" + application);
        area("binding unit", System.getProperty("bluray.bindingunit.root") + "/" + context.getXletProperty("dvb.org.id") + "/disc");
    }

    private void area(String name, String root) {
        try {
            File folder = new File(root, "saves");
            folder.mkdirs();
            File file = new File(folder, "score.txt");
            file.delete();
            FileOutputStream out = new FileOutputStream(file);
            out.write("high score 4711\n".getBytes("UTF-8"));
            out.close();
            BufferedReader in = new BufferedReader(new InputStreamReader(new FileInputStream(file), "UTF-8"));
            board.say(name + " read " + in.readLine());
            in.close();
            board.say(name + " length " + file.length() + " listed " + folder.list().length);
            if (name.equals("persistent")) {
                FileAttributes attributes = FileAttributes.getFileAttributes(file);
                attributes.setPermissions(new FileAccessPermissions(false, false, true, false, true, true));
                FileAttributes.setFileAttributes(attributes, file);
                board.say(name + " attributes set");
            }
            File renamed = new File(folder, "old.txt");
            board.say(name + " renamed " + file.renameTo(renamed) + " deleted " + renamed.delete());
        } catch (IOException problem) {
            board.fail(name, problem);
        } catch (RuntimeException problem) {
            board.fail(name, problem);
        }
    }
}
