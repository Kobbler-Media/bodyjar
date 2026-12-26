package org.dvb.event;

import java.util.ArrayList;
import java.util.List;
import org.havi.ui.event.HRcEvent;

public class UserEventRepository extends RepositoryDescriptor {
    private static final int[] TYPES = {HRcEvent.KEY_PRESSED, HRcEvent.KEY_RELEASED};

    /** Family, type and code of each event. */
    private final List events = new ArrayList();

    public UserEventRepository(String name) {
        super(null, name);
    }

    public synchronized void addUserEvent(UserEvent event) {
        add(event.getFamily(), event.getType(), event.getCode());
    }

    public synchronized UserEvent[] getUserEvent() {
        UserEvent[] all = new UserEvent[events.size()];
        for (int i = 0; i < all.length; i++) {
            int[] e = (int[]) events.get(i);
            all[i] = new UserEvent(this, e[0], e[1], e[2], 0, System.currentTimeMillis());
        }
        return all;
    }

    public synchronized void removeUserEvent(UserEvent event) {
        remove(event.getFamily(), event.getType(), event.getCode());
    }

    public synchronized void addKey(int code) {
        for (int i = 0; i < TYPES.length; i++) {
            add(UserEvent.UEF_KEY_EVENT, TYPES[i], code);
        }
    }

    public synchronized void removeKey(int code) {
        for (int i = events.size(); --i >= 0;) {
            if (((int[]) events.get(i))[2] == code) {
                events.remove(i);
            }
        }
    }

    public void addAllNumericKeys() {
        addKeys(HRcEvent.VK_0, 10);
    }

    public void addAllColourKeys() {
        addKeys(HRcEvent.VK_COLORED_KEY_0, 4);
    }

    public void addAllArrowKeys() {
        addKeys(HRcEvent.VK_LEFT, 4);
    }

    public void removeAllNumericKeys() {
        removeKeys(HRcEvent.VK_0, 10);
    }

    public void removeAllColourKeys() {
        removeKeys(HRcEvent.VK_COLORED_KEY_0, 4);
    }

    /** VK_LEFT, VK_UP, VK_RIGHT and VK_DOWN follow each other. */
    public void removeAllArrowKeys() {
        removeKeys(HRcEvent.VK_LEFT, 4);
    }

    /** A copy, as a registration keeps. */
    public synchronized UserEventRepository getNewInstance() {
        UserEventRepository copy = new UserEventRepository(getName());
        copy.events.addAll(events);
        return copy;
    }

    /** The events as they are now, for the EventManager, three numbers each. */
    synchronized int[] triples() {
        int[] all = new int[events.size() * 3];
        for (int i = 0; i < all.length; i++) {
            all[i] = ((int[]) events.get(i / 3))[i % 3];
        }
        return all;
    }

    private void addKeys(int first, int count) {
        for (int i = 0; i < count; i++) {
            addKey(first + i);
        }
    }

    private void removeKeys(int first, int count) {
        for (int i = 0; i < count; i++) {
            for (int t = 0; t < TYPES.length; t++) {
                remove(UserEvent.UEF_KEY_EVENT, TYPES[t], first + i);
            }
        }
    }

    private void add(int family, int type, int code) {
        if (find(family, type, code) < 0) {
            events.add(new int[] {family, type, code});
        }
    }

    private synchronized void remove(int family, int type, int code) {
        int at = find(family, type, code);
        if (at >= 0) {
            events.remove(at);
        }
    }

    private int find(int family, int type, int code) {
        for (int i = events.size(); --i >= 0;) {
            int[] e = (int[]) events.get(i);
            if (e[0] == family && e[1] == type && e[2] == code) {
                return i;
            }
        }
        return -1;
    }
}
