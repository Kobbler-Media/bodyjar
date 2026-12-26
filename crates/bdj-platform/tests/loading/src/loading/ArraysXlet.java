package loading;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.LinkedList;
import java.util.List;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.Vector;
import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;

/** Passes arrays of the application's own types through the library. */
public class ArraysXlet implements Xlet {
    interface Named {
        String name();
    }

    static class Base implements Named, Comparable, Serializable {
        final String name;

        Base(String name) {
            this.name = name;
        }

        public String name() {
            return name;
        }

        public int compareTo(Object o) {
            return name.compareTo(((Base) o).name);
        }

        public boolean equals(Object o) {
            return o instanceof Base && ((Base) o).name.equals(name);
        }

        public int hashCode() {
            return name.hashCode();
        }
    }

    static class Item extends Base {
        Item(String name) {
            super(name);
        }
    }

    static class ByName implements Comparator {
        public int compare(Object a, Object b) {
            return ((Named) b).name().compareTo(((Named) a).name());
        }
    }

    static class OwnStream extends ObjectInputStream {
        OwnStream(InputStream in) throws java.io.IOException {
            super(in);
        }

        protected Class resolveClass(ObjectStreamClass c) throws ClassNotFoundException {
            return Class.forName(c.getName(), false, ArraysXlet.class.getClassLoader());
        }
    }

    abstract static class Check {
        abstract boolean run() throws Throwable;
    }

    private static final Item A = new Item("a");
    private static final Item B = new Item("b");

    static String first(Item[] items) {
        return items[0].name;
    }

    private static void check(String what, Check c) {
        String result;
        try {
            result = String.valueOf(c.run());
        } catch (Throwable t) {
            result = t.toString();
        }
        System.out.println(what + ": " + result);
    }

    private static void toArray(String what, final Collection of) {
        of.add(A);
        of.add(B);
        read(what, of);
    }

    private static void read(String what, final Collection of) {
        check(what, new Check() {
            boolean run() {
                Item[] grown = (Item[]) of.toArray(new Item[0]);
                Base[] bases = (Base[]) of.toArray(new Base[2]);
                Named[] named = (Named[]) of.toArray(new Named[3]);
                return grown.length == 2 && bases[1] != null && named[1] != null && named[2] == null;
            }
        });
    }

    public void initXlet(XletContext context) {}

    public void startXlet() {
        toArray("ArrayList", new ArrayList());
        toArray("LinkedList", new LinkedList());
        toArray("Vector", new Vector());
        toArray("HashSet", new HashSet());
        toArray("TreeSet", new TreeSet());
        read("asList", Arrays.asList(new Item[] {A, B}));
        read("wrapped", Collections.unmodifiableCollection(Collections.synchronizedList(Arrays.asList(new Item[] {A, B}))));
        read("subList", new ArrayList(Arrays.asList(new Item[] {A, B, A})).subList(0, 2));
        final HashMap map = new HashMap();
        final Hashtable table = new Hashtable();
        final TreeMap tree = new TreeMap();
        map.put(A, A);
        map.put(B, B);
        table.putAll(map);
        tree.putAll(map);
        read("HashMap keys", map.keySet());
        read("HashMap values", map.values());
        read("Hashtable keys", table.keySet());
        read("Hashtable values", table.values());
        read("TreeMap keys", tree.keySet());
        read("TreeMap values", tree.values());

        check("wrong element", new Check() {
            boolean run() {
                try {
                    new ArrayList(Arrays.asList(new Object[] {A, "b"})).toArray(new Item[2]);
                    return false;
                } catch (ArrayStoreException e) {
                    return true;
                }
            }
        });
        check("arraycopy", new Check() {
            boolean run() {
                Item[] to = new Item[2];
                System.arraycopy(new Object[] {A, B}, 0, to, 0, 2);
                Named[] named = new Named[2];
                System.arraycopy(to, 0, named, 0, 2);
                try {
                    System.arraycopy(new Object[] {"a"}, 0, to, 0, 1);
                    return false;
                } catch (ArrayStoreException e) {
                    return named[1] == B;
                }
            }
        });
        check("clone", new Check() {
            boolean run() {
                Item[][] copy = (Item[][]) new Item[][] {{A}, {B}}.clone();
                return ((Item[]) copy[1].clone())[0] == B;
            }
        });
        check("sort", new Check() {
            boolean run() {
                Item[] items = {B, A, B, A, B, A, B, A, B};
                Arrays.sort(items);
                boolean up = items[0] == A && items[8] == B;
                Arrays.sort(items, new ByName());
                boolean down = items[0] == B && items[8] == A;
                List list = Arrays.asList(items);
                Collections.sort(list);
                Collections.reverse(list);
                Collections.sort(list, new ByName());
                return up && down && items[0] == B;
            }
        });
        check("fill", new Check() {
            boolean run() {
                Item[] items = new Item[3];
                Arrays.fill(items, A);
                Named[] named = new Named[3];
                Arrays.fill(named, 0, 3, A);
                Arrays.asList(items).set(1, B);
                Collections.fill(Arrays.asList(named), B);
                return items[1] == B && items[2] == A && named[2] == B && Arrays.equals(items, new Item[] {A, B, A});
            }
        });
        check("reflect", new Check() {
            boolean run() throws Exception {
                Item[] items = (Item[]) Array.newInstance(Item.class, 2);
                Array.set(items, 0, A);
                Named[][] grid = (Named[][]) Array.newInstance(Named.class, new int[] {2, 2});
                grid[1][1] = B;
                Object first = ArraysXlet.class.getDeclaredMethod("first", new Class[] {Item[].class})
                        .invoke(null, new Object[] {items});
                return Array.get(items, 0) == A && Array.getLength(grid[1]) == 2 && "a".equals(first);
            }
        });
        check("classes", new Check() {
            boolean run() throws Exception {
                Class items = new Item[0].getClass();
                return items == Item[].class
                        && items.getComponentType() == Item.class
                        && Class.forName(items.getName()) == items
                        && Class.forName(items.getName(), true, ArraysXlet.class.getClassLoader()) == items
                        && Comparable[].class.isInstance(new Item[0])
                        && Object[].class.isInstance(new Named[0])
                        && Serializable[].class.isAssignableFrom(items)
                        && Named[].class.isAssignableFrom(items)
                        && !items.isAssignableFrom(Named[].class)
                        && !String[].class.isInstance(new Item[0]);
            }
        });
        check("serial", new Check() {
            boolean run() throws Exception {
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                ObjectOutputStream out = new ObjectOutputStream(bytes);
                out.writeObject(new Item[][] {{A}, {B, null}});
                out.writeObject(new ArrayList(Arrays.asList(new Item[] {A, B})));
                out.close();
                ObjectInputStream in = new OwnStream(new ByteArrayInputStream(bytes.toByteArray()));
                Item[][] items = (Item[][]) in.readObject();
                return items[1][0].equals(B) && ((List) in.readObject()).get(1).equals(B);
            }
        });
        System.out.println("done");
    }

    public void pauseXlet() {}

    public void destroyXlet(boolean unconditional) {}
}
