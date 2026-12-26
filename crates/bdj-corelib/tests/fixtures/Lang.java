package fix;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;

public class Lang {
    static class Point implements Cloneable {
        int x = 3;
        int[] shared = {1};

        public Object clone() throws CloneNotSupportedException {
            return super.clone();
        }
    }

    static class Plain {
        Object copy() throws CloneNotSupportedException {
            return clone();
        }
    }

    static String clones() throws Exception {
        Point p = new Point();
        p.x = 9;
        Point q = (Point) p.clone();
        return Fix.of(q.x, q != p, q.shared == p.shared, q.getClass() == Point.class,
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new Plain().copy();
                    }
                }));
    }

    static String waits() throws Exception {
        Object lock = new Object();
        synchronized (lock) {
            lock.wait(1, 500);
            lock.notify();
            lock.notifyAll();
        }
        return Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                new Object().notify();
                return null;
            }
        });
    }

    static String runtime() {
        System.gc();
        Runtime r = Runtime.getRuntime();
        r.gc();
        return Fix.of(r == Runtime.getRuntime(), r.availableProcessors() > 0, r.totalMemory() > 0,
                r.freeMemory() > 0 && r.freeMemory() <= r.totalMemory(), System.getProperty("no.such", "fallback"));
    }

    static class Shouting extends Exception {
        Shouting() {
            super("quiet");
        }

        public String getMessage() {
            return "LOUD";
        }
    }

    static String messages() {
        ClassNotFoundException e = new ClassNotFoundException("a.B");
        return Fix.of(e.getMessage(), e.getLocalizedMessage(), e, new Shouting(),
                new RuntimeException(new Shouting()).getMessage(), new IllegalStateException().getMessage(),
                new IllegalStateException());
    }

    private static String heads(String trace) {
        StringBuffer out = new StringBuffer();
        String[] lines = new String[] {trace};
        java.util.StringTokenizer t = new java.util.StringTokenizer(lines[0], "\n");
        while (t.hasMoreTokens()) {
            String line = t.nextToken();
            if (!line.startsWith("\t")) {
                out.append(line).append(';');
            }
        }
        return out.toString();
    }

    static String traces() {
        Exception e = new RuntimeException("outer", new IllegalStateException("inner"));
        StringWriter w = new StringWriter();
        PrintWriter pw = new PrintWriter(w);
        e.printStackTrace(pw);
        pw.flush();
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        PrintStream ps = new PrintStream(b);
        e.printStackTrace(ps);
        ps.flush();
        return Fix.of(heads(w.toString()), heads(b.toString()));
    }

    public interface Shape {
        int area();
    }

    public static class Square implements Shape {
        public static int made = 0;
        public int side = 2;

        public Square() {
            made++;
        }

        public int area() {
            return side * side;
        }

        public Object grow(int by, String why) {
            side += by;
            return why + side;
        }

        public static long twice(long v) {
            return v * 2;
        }

        public void fail() {
            throw new IllegalStateException("no");
        }
    }

    public static class NeedsArgument {
        public NeedsArgument(int a) {}
    }

    public static class Explodes {
        public Explodes() {
            throw new ArithmeticException("boom");
        }
    }

    static String instances() throws Exception {
        Shape s = (Shape) Square.class.newInstance();
        return Fix.of(s.area(), Class.forName("java.util.ArrayList").newInstance(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Shape.class.newInstance();
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return NeedsArgument.class.newInstance();
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Explodes.class.newInstance();
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return int[].class.newInstance();
                    }
                }));
    }

    static String classes() throws Exception {
        return Fix.of(Square.class.getName(), int[].class.getName(), String[].class.getName(), Shape.class,
                Square.class.isInstance(new Square()), Shape.class.isInstance(new Square()), Shape.class.isInstance("x"),
                Shape.class.isInstance(null), Comparable.class.isInstance("x"), Object[].class.isInstance(new String[0]),
                Shape.class.isAssignableFrom(Square.class), Square.class.isAssignableFrom(Shape.class),
                Object.class.isAssignableFrom(int[].class), Integer.TYPE.isAssignableFrom(Integer.TYPE),
                Object.class.isAssignableFrom(Integer.TYPE), Shape.class.isInterface(), int[].class.isArray(),
                Square.class.getSuperclass(), int[][].class.getComponentType(), Square.class.getComponentType(),
                Square.class.getInterfaces()[0], Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Class.forName("no.Such");
                    }
                }));
    }

    static String methods() throws Exception {
        Square s = new Square();
        Method grow = Square.class.getMethod("grow", new Class[] {Integer.TYPE, String.class});
        Method area = Shape.class.getMethod("area", null);
        Method twice = Square.class.getMethod("twice", new Class[] {Long.TYPE});
        return Fix.of(grow.invoke(s, new Object[] {new Integer(3), "side "}), area.invoke(s, null),
                twice.invoke(null, new Object[] {new Integer(21)}), grow.getName(), grow.getReturnType(),
                grow.getParameterTypes().length, twice.getModifiers(), grow.getDeclaringClass(),
                Square.class.getMethod("toString", null).getDeclaringClass());
    }

    static String badMethods() throws Exception {
        Method fail = Square.class.getMethod("fail", new Class[0]);
        String cause;
        try {
            cause = "returned " + fail.invoke(new Square(), new Object[0]);
        } catch (InvocationTargetException e) {
            cause = Fix.of(e.getTargetException(), e.getCause());
        }
        Method area = Square.class.getMethod("area", null);
        return Fix.of(cause, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Square.class.getMethod("nope", null);
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Square.class.getMethod("area", new Class[] {String.class});
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return area.invoke(null, null);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return area.invoke("x", null);
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return area.invoke(new Square(), new Object[] {"extra"});
                    }
                }));
    }

    static String fields() throws Exception {
        Square s = new Square();
        Field side = Square.class.getField("side");
        side.set(s, new Integer(7));
        Field made = Square.class.getField("made");
        made.set(null, new Integer(50));
        return Fix.of(side.get(s), side.getInt(s), made.get(null), Square.made, side.getType(), side.getName(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return Square.class.getField("nope");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        side.set(s, "x");
                        return null;
                    }
                }));
    }

    static String resources() {
        return Fix.of(Lang.class.getResourceAsStream("/no/such") == null, Lang.class.getResource("nope") == null);
    }
}
