package org.dvb.user;

import java.util.Arrays;

/** A named list of values, the most favoured first. */
public class Preference {
    private String name;
    /** Replaced as a whole on every change, so that readers need no lock. */
    private volatile String[] values = {};

    protected Preference() {
    }

    public Preference(String name, String value) {
        this(name, value == null ? new String[0] : new String[] {value});
    }

    public Preference(String name, String[] value) {
        this.name = name;
        values = (String[]) value.clone();
    }

    public void add(String value) {
        place(value, Integer.MAX_VALUE);
    }

    public void add(String[] value) {
        for (int i = 0; i < value.length; i++) place(value[i], Integer.MAX_VALUE);
    }

    public void add(int position, String value) {
        place(value, position);
    }

    public void setMostFavourite(String value) {
        place(value, 0);
    }

    /** Puts a value at a position, or at the nearest end; it leaves the place it had. */
    private synchronized void place(String value, int position) {
        remove(value);
        int at = Math.max(0, Math.min(position, values.length));
        String[] longer = new String[values.length + 1];
        System.arraycopy(values, 0, longer, 0, at);
        longer[at] = value;
        System.arraycopy(values, at, longer, at + 1, values.length - at);
        values = longer;
    }

    public synchronized void remove(String value) {
        int at = getPosition(value);
        if (at < 0) return;
        String[] shorter = new String[values.length - 1];
        System.arraycopy(values, 0, shorter, 0, at);
        System.arraycopy(values, at + 1, shorter, at, shorter.length - at);
        values = shorter;
    }

    public synchronized void removeAll() {
        values = new String[0];
    }

    public String getName() {
        return name;
    }

    public String[] getFavourites() {
        return (String[]) values.clone();
    }

    public String getMostFavourite() {
        String[] all = values;
        return all.length == 0 ? null : all[0];
    }

    public int getPosition(String value) {
        return Arrays.asList(values).indexOf(value);
    }

    public boolean hasValue() {
        return values.length != 0;
    }

    public String toString() {
        String list = Arrays.asList(values).toString();
        return "Preference:" + name + list.replaceAll(", ", ",");
    }
}
