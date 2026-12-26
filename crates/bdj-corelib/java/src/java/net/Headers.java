package java.net;

import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;
import java.util.Vector;

/** Ordered header fields; names match without regard to case. */
final class Headers {
    private final Vector names = new Vector();
    private final Vector values = new Vector();

    void set(String name, String value) {
        for (int i = names.size() - 1; i >= 0; i--) {
            if (name.equalsIgnoreCase(name(i))) {
                names.removeElementAt(i);
                values.removeElementAt(i);
            }
        }
        add(name, value);
    }

    void add(String name, String value) {
        names.addElement(name);
        values.addElement(value);
    }

    /** Unmodifiable: each name once, with the list of its values. */
    Map asMap() {
        Map out = new HashMap();
        for (int i = 0; i < names.size(); i++) {
            String name = name(i);
            boolean repeated = false;
            for (int j = 0; j < i; j++) {
                repeated |= name.equalsIgnoreCase(name(j));
            }
            if (!repeated) {
                ArrayList all = new ArrayList();
                for (int j = i; j < names.size(); j++) {
                    if (name.equalsIgnoreCase(name(j))) {
                        all.add(value(j));
                    }
                }
                out.put(name, Collections.unmodifiableList(all));
            }
        }
        return Collections.unmodifiableMap(out);
    }

    String get(String name) {
        for (int i = names.size() - 1; i >= 0; i--) {
            if (name(i).equalsIgnoreCase(name)) {
                return value(i);
            }
        }
        return null;
    }

    String name(int i) {
        return i >= 0 && i < names.size() ? (String) names.elementAt(i) : null;
    }

    String value(int i) {
        return i >= 0 && i < values.size() ? (String) values.elementAt(i) : null;
    }
}
