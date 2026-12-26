import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Paths;

import acceptance.MenuXlet;

/** Writes the fixture jar, then runs MenuXlet on a JDK to produce reference-output.txt. */
public class Reference {

    public static void main(String[] args) throws IOException {
        if (args.length != 1) {
            throw new IllegalArgumentException(
                "usage: Reference <path-to-committed-00001.jar>");
        }
        File dir = new File("/tmp/bodyjar-acceptance");
        File jar = new File(MenuXlet.JAR_PATH);
        File missing = new File("/tmp/bodyjar-acceptance/nope.jar");
        scrub(jar);
        scrub(missing);
        dir.mkdirs();
        Files.write(jar.toPath(), Files.readAllBytes(Paths.get(args[0])));
        try {
            MenuXlet.run();
        } finally {
            scrub(jar);
            scrub(missing);
            dir.delete();
        }
    }

    static void scrub(File f) {
        try {
            Files.deleteIfExists(f.toPath());
        } catch (IOException e) {
            throw new RuntimeException("scrub failed: " + f, e);
        }
    }
}