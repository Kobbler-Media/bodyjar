package org.bluray.net;

import javax.tv.locator.Locator;

/** Compile-time stub; the platform supplies the real class. */
public class BDLocator implements Locator {
    public BDLocator(String url) {}

    public boolean isPlayListItem() { return true; }
    public int getPlayListId() { return 0; }
    public int getPlayItemId() { return -1; }
    public int getMarkId() { return -1; }
    public String toExternalForm() { return ""; }
}
