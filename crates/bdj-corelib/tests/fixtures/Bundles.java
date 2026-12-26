package fix;

import java.io.ByteArrayInputStream;
import java.util.Enumeration;
import java.util.ListResourceBundle;
import java.util.Locale;
import java.util.MissingResourceException;
import java.util.PropertyResourceBundle;
import java.util.ResourceBundle;
import java.util.TreeSet;

public class Bundles {
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() {
            return new Object[][] {{"yes", "yes"}, {"no", "no"}, {"list", new String[] {"a", "b"}}, {"n", new Integer(3)}};
        }
    }

    public static class Words_fr extends ListResourceBundle {
        protected Object[][] getContents() {
            return new Object[][] {{"yes", "oui"}, {"no", "non"}};
        }
    }

    public static class Words_fr_CA extends ListResourceBundle {
        protected Object[][] getContents() {
            return new Object[][] {{"yes", "ouais"}};
        }
    }

    public static class Words_en extends ListResourceBundle {
        protected Object[][] getContents() {
            return new Object[][] {{"yes", "aye"}};
        }
    }

    private static final String BASE = Bundles.class.getName() + "$Words";

    private static String words(Locale l) {
        ResourceBundle b = ResourceBundle.getBundle(BASE, l);
        return b.getString("yes") + b.getString("no") + b.getObject("n") + b.getLocale();
    }

    private static String keys(ResourceBundle b) {
        TreeSet all = new TreeSet();
        for (Enumeration e = b.getKeys(); e.hasMoreElements();) {
            all.add(e.nextElement());
        }
        return all.toString();
    }

    static String lookup() {
        return Fix.of(words(Locale.FRANCE), words(Locale.CANADA_FRENCH), words(Locale.US), words(Locale.GERMANY),
                words(new Locale("fr", "CA", "X")), ResourceBundle.getBundle(BASE).getStringArray("list").length,
                keys(ResourceBundle.getBundle(BASE, Locale.FRENCH)),
                ResourceBundle.getBundle(BASE, Locale.FRENCH) == ResourceBundle.getBundle(BASE, Locale.FRENCH));
    }

    static String missing() {
        String text = "none";
        try {
            ResourceBundle.getBundle("fix.Absent", Locale.FRANCE);
        } catch (MissingResourceException e) {
            text = e.getMessage() + "," + e.getClassName() + "," + e.getKey();
        }
        String key = "none";
        try {
            ResourceBundle.getBundle(BASE, Locale.FRENCH).getObject("absent");
        } catch (MissingResourceException e) {
            key = e.getMessage() + "," + e.getClassName() + "," + e.getKey();
        }
        return Fix.of(text, key, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return ResourceBundle.getBundle(BASE).getString("n");
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return ResourceBundle.getBundle(null);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return ResourceBundle.getBundle(BASE).getObject(null);
            }
        }));
    }

    static String properties() throws Exception {
        final ResourceBundle b = new PropertyResourceBundle(new ByteArrayInputStream("a=1\nb = \\u00e9\n".getBytes()));
        return Fix.of(b.getString("a"), b.getString("b"), keys(b), b.getLocale(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return b.getString("c");
            }
        }));
    }
}
