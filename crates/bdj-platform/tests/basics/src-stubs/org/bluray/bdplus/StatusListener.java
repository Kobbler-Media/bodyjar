package org.bluray.bdplus;

import java.util.EventListener;

public interface StatusListener extends EventListener {
    void receive(int data);
}
