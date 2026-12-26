package fix;

import java.io.IOException;
import java.lang.reflect.Array;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.lang.reflect.UndeclaredThrowableException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

public class Reflect {
    interface Shape extends Comparable {
        int SIDES = 4;

        double area(double scale) throws IOException;
    }

    public static class Base {
        protected int kept = 1;
        public static String shared = "s";
        public long count = 5;

        public Base() {}

        public String who() {
            return "base";
        }

        private String secret() {
            return "base secret";
        }
    }

    public static final class Box extends Base implements Shape {
        public final String label;
        private transient short depth = 3;
        volatile char c = 'c';

        public Box(String label, int n) throws IOException {
            this.label = label + n;
            if (n < 0) {
                throw new IOException("negative");
            }
        }

        private Box(double d) {
            label = "d" + d;
        }

        public double area(double scale) {
            return 2 * scale;
        }

        public int compareTo(Object o) {
            return -1;
        }

        public String who() {
            return "box";
        }

        private String secret() {
            return "box secret";
        }

        static synchronized int[] numbers(int[] a, String[][] b) {
            return a;
        }
    }

    public abstract static class Partial {
        public Partial() {}
    }

    private static String sorted(Object[] all) {
        List l = new ArrayList();
        for (int i = 0; i < all.length; i++) {
            l.add(all[i].toString());
        }
        Collections.sort(l);
        return String.valueOf(l);
    }

    static String listed() {
        return Fix.of(sorted(Box.class.getDeclaredFields()), sorted(Box.class.getFields()),
                sorted(Base.class.getDeclaredMethods()), sorted(Box.class.getConstructors()),
                sorted(Box.class.getDeclaredConstructors()), sorted(Shape.class.getMethods()),
                sorted(Shape.class.getFields()), Box.class.getMethods().length);
    }

    static String lookups() throws Exception {
        Method numbers = Box.class.getDeclaredMethod("numbers", new Class[] {int[].class, String[][].class});
        return Fix.of(numbers, Box.class.getMethod("who", null).getDeclaringClass(),
                Box.class.getMethod("hashCode", null), Box.class.getField("shared"), Box.class.getField("SIDES"),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Box.class.getDeclaredMethod("getClass", null);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Box.class.getMethod("secret", null);
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Box.class.getField("depth");
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Box.class.getConstructor(null);
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Box.class.getDeclaredField("count");
            }
        }),
                numbers.equals(Box.class.getDeclaredMethod("numbers", numbers.getParameterTypes())),
                Shape.class.getMethod("area", new Class[] {Double.TYPE}).getExceptionTypes()[0]);
    }

    static String classes() {
        return Fix.of(Box.class.getDeclaringClass(), Box.class.getModifiers(), Shape.class.getModifiers(),
                Partial.class.getModifiers() & ~Modifier.STATIC, Object[].class.getSuperclass(), Shape.class.getSuperclass(),
                Reflect.class.getDeclaredClasses().length, Box.class.getClasses().length, String.class.getDeclaringClass(),
                int[][].class.getComponentType(), Integer.TYPE.getModifiers());
    }

    static String construction() throws Exception {
        final Constructor c = Box.class.getConstructor(new Class[] {String.class, Integer.TYPE});
        Constructor hidden = Box.class.getDeclaredConstructor(new Class[] {Double.TYPE});
        hidden.setAccessible(true);
        Object made = c.newInstance(new Object[] {"n", new Short((short) 7)});
        String cause = "none";
        try {
            c.newInstance(new Object[] {"n", new Integer(-1)});
        } catch (InvocationTargetException e) {
            cause = e.getTargetException().toString() + e.getCause().getMessage();
        }
        return Fix.of(((Box) made).label, ((Box) made).count, ((Box) hidden.newInstance(new Object[] {new Float(1.5f)})).label,
                cause, c, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return c.newInstance(new Object[] {"one"});
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return c.newInstance(new Object[] {"n", new Long(1)});
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Partial.class.getConstructor(null).newInstance(null);
            }
        }),
                String.class.getConstructor(new Class[] {String.class}).newInstance(new Object[] {"copied"}));
    }

    static String calls() throws Exception {
        final Box box = new Box("b", 1);
        Method secret = Base.class.getDeclaredMethod("secret", null);
        secret.setAccessible(true);
        Method own = Box.class.getDeclaredMethod("secret", null);
        own.setAccessible(true);
        final Method who = Base.class.getMethod("who", null);
        Method area = Shape.class.getMethod("area", new Class[] {Double.TYPE});
        area.setAccessible(true);
        return Fix.of(secret.invoke(box, null), own.invoke(box, null), who.invoke(box, null),
                who.invoke(new Base(), new Object[0]), area.invoke(box, new Object[] {new Integer(4)}),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return who.invoke("text", null);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return who.invoke(null, null);
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return who.invoke(box, new Object[1]);
            }
        }));
    }

    static String fieldAccess() throws Exception {
        final Box box = new Box("b", 1);
        final Field depth = Box.class.getDeclaredField("depth");
        depth.setAccessible(true);
        depth.setShort(box, (short) 9);
        Field c = Box.class.getDeclaredField("c");
        c.setAccessible(true);
        c.set(box, new Character('z'));
        final Field count = Base.class.getField("count");
        count.setInt(box, 8);
        Field shared = Base.class.getField("shared");
        shared.set(null, "changed");
        String after = Base.shared;
        shared.set(null, "s");
        return Fix.of(box.depth, box.c, box.count, after, depth.getInt(box), depth.getDouble(box), c.getInt(box),
                count.getFloat(box), count.get(box), Shape.class.getField("SIDES").get(null),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(count.getInt(box));
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Byte(depth.getByte(box));
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return depth.get("text");
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        depth.set(box, new Integer(1));
                        return "set";
                    }
                }));
    }

    static String arrays() {
        final int[] ints = (int[]) Array.newInstance(Integer.TYPE, 3);
        Array.setInt(ints, 1, 5);
        Array.set(ints, 2, new Byte((byte) 6));
        String[][] grid = (String[][]) Array.newInstance(String.class, new int[] {2, 3});
        Array.set(grid[1], 2, "x");
        final Object[] names = (Object[]) Array.newInstance(String.class, 1);
        return Fix.of(ints[1] + ints[2], Array.getLength(ints), Array.get(ints, 1), Array.getDouble(ints, 1),
                grid.getClass(), grid[1][2], grid[0].length, Array.newInstance(int[].class, 2).getClass(),
                Array.getBoolean(new boolean[] {true}, 0), Array.getChar(new char[] {'q'}, 0),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Array.get("text", 0);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Array.get(ints, 3);
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Array.newInstance(Integer.TYPE, -1);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Array.newInstance(Void.TYPE, 1);
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Short(Array.getShort(ints, 0));
            }
        }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        Array.set(names, 0, new Integer(1));
                        return "set";
                    }
                }));
    }

    static String modifiers() {
        return Fix.of(Modifier.toString(0xfff), Modifier.toString(Modifier.PUBLIC | Modifier.STATIC | Modifier.FINAL),
                Modifier.toString(0).length(), Modifier.isAbstract(1024), Modifier.isPrivate(1), Modifier.isStrict(2048));
    }

    static class Echo implements InvocationHandler {
        Method last;

        public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
            last = method;
            if (method.getName().equals("area")) {
                double scale = ((Double) args[0]).doubleValue();
                if (scale < -1) {
                    throw new InterruptedException();
                }
                if (scale < 0) {
                    throw new IOException("declared");
                }
                return args[0];
            }
            if (method.getName().equals("compareTo")) {
                return args[0] == null ? null : new Integer(args.length);
            }
            return method.getName().equals("toString") ? "proxy" + (args == null) : null;
        }
    }

    static String proxies() throws Exception {
        final Echo echo = new Echo();
        Class[] interfaces = {Shape.class, Runnable.class};
        final Object p = Proxy.newProxyInstance(Reflect.class.getClassLoader(), interfaces, echo);
        final Shape shape = (Shape) p;
        double area = shape.area(2.5);
        Object owner = echo.last.getDeclaringClass();
        ((Runnable) p).run();
        return Fix.of(area, owner, echo.last, shape.compareTo("x"), p.toString(), Proxy.isProxyClass(p.getClass()),
                Proxy.isProxyClass(Echo.class), Proxy.getInvocationHandler(p) == echo, p.getClass().getInterfaces().length,
                p.getClass() == Proxy.getProxyClass(Reflect.class.getClassLoader(), interfaces), p instanceof Proxy,
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Double(shape.area(-1));
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Double(shape.area(-2));
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(shape.compareTo(null));
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Proxy.getInvocationHandler("text");
            }
        }),
                Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Proxy.getProxyClass(Reflect.class.getClassLoader(), new Class[] {String.class});
            }
        }),
                new UndeclaredThrowableException(new IOException("io")).getUndeclaredThrowable().getMessage());
    }
}
