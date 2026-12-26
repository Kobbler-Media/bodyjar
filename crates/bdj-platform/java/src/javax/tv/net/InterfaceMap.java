package javax.tv.net;

import java.io.IOException;
import java.net.InetAddress;
import javax.tv.locator.InvalidLocatorException;
import javax.tv.locator.Locator;

public class InterfaceMap {
    /** Nothing on a disc is delivered over IP, so no locator has a local address. */
    public static InetAddress getLocalAddress(Locator locator) throws InvalidLocatorException, IOException {
        throw new InvalidLocatorException(locator, "not an IP service");
    }
}
