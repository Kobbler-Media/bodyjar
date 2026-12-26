package org.bodyjar;

import java.util.LinkedList;

/** Hands items from many threads to one, in order. Once closed it accepts nothing more but still gives out what it holds. */
public final class Mailbox {
    private final LinkedList items = new LinkedList();
    private boolean closed;

    /** False when the mailbox is closed. */
    public synchronized boolean put(Object item) {
        if (closed) return false;
        items.addLast(item);
        notifyAll();
        return true;
    }

    public synchronized void close() {
        closed = true;
        notifyAll();
    }

    /** Waits for an item; null means closed and empty. */
    public synchronized Object take() throws InterruptedException {
        while (items.isEmpty()) {
            if (closed) return null;
            wait();
        }
        return items.removeFirst();
    }

    /** {@link #take} for the thread that serves the mailbox: applications interrupt whole thread groups, which must not end it. */
    Object next() {
        while (true) {
            try {
                return take();
            } catch (InterruptedException e) {
                continue;
            }
        }
    }

    public synchronized Object[] waiting() {
        return items.toArray();
    }
}
