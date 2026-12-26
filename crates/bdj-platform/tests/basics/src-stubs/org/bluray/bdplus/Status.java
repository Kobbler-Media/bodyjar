package org.bluray.bdplus;

public class Status {
    public static native Status getInstance();

    public static native void shutdown();

    public native void addListener(StatusListener listener);

    public native void removeListener(StatusListener listener);

    public native int get();

    public native void set(int data);

    public native void send(int data);

    public native void receive(int data);
}
