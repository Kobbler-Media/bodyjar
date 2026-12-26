package loading;

import java.io.InputStream;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Locale;
import java.util.ResourceBundle;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import org.dvb.lang.DVBClassLoader;

/** Loads classes the application did not come with. */
public class LoaderXlet implements Xlet {
    static int initialized;

    /** Defines classes from bytes it reads itself. */
    private static final class Own extends ClassLoader {
        Own(ClassLoader parent) {
            super(parent);
        }

        protected Class findClass(String name) throws ClassNotFoundException {
            InputStream in = getClass().getResourceAsStream("/plugins/" + name.replace('.', '/') + ".class");
            if (in == null) throw new ClassNotFoundException(name);
            try {
                byte[] data = new byte[in.available()];
                int n = in.read(data);
                Class c = defineClass(name, data, 0, n);
                resolveClass(c);
                return c;
            } catch (java.io.IOException e) {
                throw new ClassNotFoundException(e.toString());
            }
        }
    }

    private static void print(String line) {
        System.out.println(line);
    }

    public void initXlet(XletContext context) {
    }

    public void pauseXlet() {
    }

    public void destroyXlet(boolean force) {
    }

    public void startXlet() {
        try {
            platform();
            URL jar = new URL("file:/disc/00002.jar");
            use("dvb jar", DVBClassLoader.newInstance(new URL[] {jar}));
            use("dvb directory", DVBClassLoader.newInstance(new URL[] {new URL("file:/plugins/")}, getClass().getClassLoader()));
            use("url", new URLClassLoader(new URL[] {jar}));
            own();
            failures(jar);
        } catch (Throwable t) {
            print("failed: " + t);
            t.printStackTrace();
        }
        print("done");
    }

    private void platform() throws Exception {
        ClassLoader mine = getClass().getClassLoader();
        print("loader " + (mine != null) + " " + (mine == LoaderXlet.class.getClassLoader()) + " "
            + (mine == Thread.currentThread().getContextClassLoader()) + " " + (mine == ClassLoader.getSystemClassLoader()));
        print("platform " + "".getClass().getClassLoader() + " " + Xlet.class.getClassLoader());
        print("same " + (mine.loadClass("loading.LoaderXlet") == getClass()) + " "
            + (Class.forName("loading.LoaderXlet", true, mine) == getClass()));
        print("package " + getClass().getPackage().getName());
        print("from " + getClass().getProtectionDomain().getCodeSource().getLocation() + " "
            + "".getClass().getProtectionDomain().getCodeSource());
        print("primitive " + int.class.getClassLoader() + " array " + (LoaderXlet[].class.getClassLoader() == null));
    }

    private void use(String what, ClassLoader loader) throws Exception {
        Class c = loader.loadClass("plug.Plug");
        Greeter greeter = (Greeter) c.newInstance();
        print(what + ": " + greeter.greet());
        print(what + ": " + (c.getClassLoader() == loader) + " " + (greeter.getClass() == c) + " "
            + (loader.loadClass("plug.Plug") == c) + " " + (Class.forName("plug.Plug", true, loader) == c) + " "
            + Greeter.class.isAssignableFrom(c) + " " + c.getSuperclass().getName());
        // The parent's class wins over the plug-in's copy.
        print(what + ": " + (loader.loadClass("loading.Greeter") == Greeter.class));
        print(what + ": " + (loader.getResource("plug/note.txt") != null) + " " + loader.getResource("plug/none.txt"));
        print(what + ": " + c.getProtectionDomain().getCodeSource().getLocation() + " "
            + ResourceBundle.getBundle("plug.words", Locale.ENGLISH, loader).getString("word"));
    }

    private void own() throws Exception {
        Own loader = new Own(getClass().getClassLoader());
        loader.loadClass("plug.Helper");
        Greeter greeter = (Greeter) loader.loadClass("plug.Plug").newInstance();
        print("own: " + greeter.greet().startsWith("hello") + " " + (greeter.getClass().getClassLoader() == loader));
    }

    private void failures(URL jar) throws Exception {
        ClassLoader loader = DVBClassLoader.newInstance(new URL[] {jar, new URL("file:/nowhere.jar"), null});
        String[] names = {"plug.Missing", "", "broken.Broken"};
        for (int i = 0; i < names.length; i++) {
            try {
                print("loaded " + loader.loadClass(names[i]));
            } catch (ClassNotFoundException e) {
                print("not found " + names[i]);
            } catch (LinkageError e) {
                print("bad " + names[i]);
            }
        }
        try {
            Class.forName("plug.Plug");
            print("leaked");
        } catch (ClassNotFoundException e) {
            print("not the application's");
        }
    }
}
