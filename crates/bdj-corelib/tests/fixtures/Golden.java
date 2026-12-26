package fix;

import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.TreeMap;

/** Prints what every fixture method returns on a real JDK, for expected.txt. */
public class Golden {
    public static void main(String[] classes) throws Exception {
        for (String name : classes) {
            TreeMap<String, Method> methods = new TreeMap<>();
            for (Method m : Class.forName("fix." + name).getDeclaredMethods()) {
                if (m.getParameterCount() == 0 && m.getReturnType() == String.class && !m.isSynthetic()) {
                    methods.put(m.getName(), m);
                }
            }
            for (Method m : methods.values()) {
                try {
                    String value = (String) m.invoke(null);
                    System.out.println(name + "." + m.getName() + "=" + escape(value));
                } catch (InvocationTargetException e) {
                    throw new Error(name + "." + m.getName(), e.getCause());
                }
            }
        }
    }

    private static String escape(String s) {
        StringBuilder out = new StringBuilder();
        for (char c : s.toCharArray()) {
            if (c >= ' ' && c < 127 && c != '\\') {
                out.append(c);
            } else {
                out.append(String.format("\\u%04x", (int) c));
            }
        }
        return out.toString();
    }
}
