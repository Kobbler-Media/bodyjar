package fix;

import java.lang.ref.PhantomReference;
import java.lang.ref.Reference;
import java.lang.ref.ReferenceQueue;
import java.lang.ref.SoftReference;
import java.lang.ref.WeakReference;
import java.util.Date;
import java.util.Iterator;
import java.util.Map;
import java.util.Timer;
import java.util.TimerTask;
import java.util.WeakHashMap;

public class Locals {
    private static void run(Thread t) throws InterruptedException {
        t.start();
        t.join();
    }

    static String perThread() throws Exception {
        final StringBuffer seen = new StringBuffer();
        final ThreadLocal counted = new ThreadLocal() {
            private int next;

            protected synchronized Object initialValue() {
                return new Integer(next++);
            }
        };
        final ThreadLocal plain = new ThreadLocal();
        plain.set("main");
        seen.append(counted.get()).append(counted.get()).append(plain.get());
        run(new Thread() {
            public void run() {
                seen.append(counted.get()).append(plain.get());
                plain.set("other");
                counted.set(null);
                seen.append(plain.get()).append(counted.get());
            }
        });
        seen.append(plain.get()).append(counted.get());
        counted.remove();
        return Fix.of(seen, counted.get());
    }

    static String inherited() throws Exception {
        final StringBuffer seen = new StringBuffer();
        final InheritableThreadLocal local = new InheritableThreadLocal() {
            protected Object childValue(Object parent) {
                return parent + "+";
            }
        };
        local.set("a");
        Thread child = new Thread() {
            public void run() {
                seen.append(local.get());
                local.set("child");
                try {
                    Locals.run(new Thread() {
                        public void run() {
                            seen.append(local.get());
                        }
                    });
                } catch (InterruptedException e) {
                    seen.append(e);
                }
            }
        };
        local.set("b");
        run(child);
        return Fix.of(seen, local.get());
    }

    static String groups() throws Exception {
        final ThreadGroup outer = new ThreadGroup("outer");
        ThreadGroup inner = new ThreadGroup(outer, "inner");
        inner.setMaxPriority(4);
        final Object gate = new Object();
        final boolean[] open = {false};
        Runnable waits = new Runnable() {
            public void run() {
                synchronized (gate) {
                    try {
                        while (!open[0]) {
                            gate.wait(1000);
                        }
                    } catch (InterruptedException e) {
                        open[0] = true;
                    }
                }
            }
        };
        Thread a = new Thread(outer, waits, "a");
        Thread b = new Thread(inner, waits, "b");
        int before = outer.activeCount();
        a.start();
        b.start();
        Thread[] all = new Thread[4];
        ThreadGroup[] below = new ThreadGroup[4];
        String during = Fix.of(outer.activeCount(), inner.activeCount(), outer.enumerate(all), outer.enumerate(all, false),
                all[0].getName(), outer.enumerate(below), below[0].getName(), outer.activeGroupCount());
        synchronized (gate) {
            open[0] = true;
            gate.notifyAll();
        }
        a.join();
        b.join();
        ThreadGroup current = Thread.currentThread().getThreadGroup();
        return Fix.of(before, during, outer.activeCount(), a.getThreadGroup(), outer.getParent() == current,
                outer.parentOf(inner), inner.parentOf(outer), outer.parentOf(outer), b.getPriority(), inner.getMaxPriority(),
                inner, new Thread(inner, "c").getThreadGroup().getName(), new Thread("d").getThreadGroup() == current,
                Thread.currentThread() == Thread.currentThread(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new ThreadGroup(null, "x");
            }
        }));
    }

    static String references() throws Exception {
        final ReferenceQueue q = new ReferenceQueue();
        Object kept = "kept";
        WeakReference weak = new WeakReference(kept, q);
        SoftReference soft = new SoftReference(kept);
        PhantomReference phantom = new PhantomReference(kept, q);
        String before = Fix.of(weak.get(), soft.get(), phantom.get(), weak.isEnqueued(), q.poll());
        boolean first = weak.enqueue();
        boolean again = weak.enqueue();
        Reference out = q.remove();
        phantom.enqueue();
        Reference timed = q.remove(1000);
        weak.clear();
        soft.clear();
        return Fix.of(before, first, again, out == weak, weak.isEnqueued(), timed == phantom, q.remove(10), soft.enqueue(),
                weak.get(), soft.get(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return q.remove(-1);
            }
        }));
    }

    /** Whether what {@code r} held is collected once enough has been allocated after it. */
    private static boolean goes(WeakReference r) {
        for (int i = 0; i < 3000 && r.get() != null; i++) {
            byte[] filler = new byte[65536];
            filler[i] = 1;
            if (i % 100 == 0) {
                System.gc();
            }
        }
        return r.get() == null;
    }

    private static WeakReference lost(ReferenceQueue q) {
        return new WeakReference(new int[100], q);
    }

    static String collected() throws Exception {
        ReferenceQueue q = new ReferenceQueue();
        WeakReference lost = lost(q);
        int[] kept = new int[100];
        WeakReference held = new WeakReference(kept);
        final ThreadLocal local = new ThreadLocal();
        final WeakReference[] ofThread = new WeakReference[1];
        Thread t = new Thread() {
            public void run() {
                int[] value = new int[100];
                ofThread[0] = new WeakReference(value);
                local.set(value);
            }
        };
        t.start();
        t.join();
        t = null;
        WeakHashMap map = new WeakHashMap();
        map.put(new int[1], "gone");
        WeakReference key = new WeakReference(map.keySet().iterator().next());
        boolean gone = goes(lost);
        return Fix.of(gone, q.remove(1000) == lost, goes(ofThread[0]), goes(key) ? map.size() : -1, held.get() == kept, local.get());
    }

    static String weakMap() {
        final WeakHashMap m = new WeakHashMap();
        String[] keys = {"a", "b", "c"};
        for (int i = 0; i < keys.length; i++) {
            m.put(keys[i], new Integer(i));
        }
        m.put(null, "null");
        Object old = m.put(new String("a"), "again");
        int sum = 0;
        for (Iterator it = m.entrySet().iterator(); it.hasNext();) {
            Map.Entry e = (Map.Entry) it.next();
            sum += e.getKey() == null ? 100 : ((String) e.getKey()).charAt(0);
            if ("b".equals(e.getKey())) {
                it.remove();
            } else if ("c".equals(e.getKey())) {
                e.setValue("changed");
            }
        }
        return Fix.of(old, sum, m.size(), m.get("a"), m.get("b"), m.get("c"), m.get(null), m.containsKey("b"),
                m.containsValue("changed"), m.remove("a"), m.remove("a"), m.keySet().size());
    }

    private static TimerTask counting(final int[] runs) {
        return new TimerTask() {
            public void run() {
                synchronized (runs) {
                    runs[0]++;
                    runs.notifyAll();
                }
            }
        };
    }

    static String timerTasks() throws Exception {
        final Timer timer = new Timer("fixture", true);
        final Object done = new Object();
        final boolean[] ran = {false};
        TimerTask once = new TimerTask() {
            public void run() {
                synchronized (done) {
                    ran[0] = true;
                    done.notifyAll();
                }
            }
        };
        timer.schedule(once, new Date());
        synchronized (done) {
            while (!ran[0]) {
                done.wait(10000);
            }
        }
        final TimerTask waiting = counting(new int[1]);
        timer.schedule(waiting, 3600000);
        TimerTask repeating = counting(new int[1]);
        timer.schedule(repeating, new Date(System.currentTimeMillis() + 3600000), 1000);
        final TimerTask fresh = counting(new int[1]);
        String cancels = Fix.of(once.cancel(), waiting.cancel(), waiting.cancel(), repeating.cancel(), fresh.cancel());
        String faults = Fix.of(scheduling(timer, waiting, 5), scheduling(timer, counting(new int[1]), -5), scheduling(timer, null, 5));
        timer.cancel();
        return Fix.of(cancels, faults, scheduling(timer, counting(new int[1]), 5), waiting instanceof Runnable);
    }

    private static String scheduling(final Timer timer, final TimerTask task, final long delay) {
        return Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                timer.schedule(task, delay);
                return "scheduled";
            }
        });
    }
}
