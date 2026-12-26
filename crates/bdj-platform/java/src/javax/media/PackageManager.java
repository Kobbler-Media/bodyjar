package javax.media;

import java.util.Vector;

/** Where applications register their own data sources and players. */
public class PackageManager {
    private static Vector protocols = new Vector();
    private static Vector contents = new Vector();
    private static Vector pendingProtocols = new Vector();
    private static Vector pendingContents = new Vector();

    public static Vector getProtocolPrefixList() {
        return protocols;
    }

    public static void setProtocolPrefixList(Vector list) {
        pendingProtocols = list;
    }

    public static void commitProtocolPrefixList() {
        protocols = (Vector) pendingProtocols.clone();
    }

    public static Vector getContentPrefixList() {
        return contents;
    }

    public static void setContentPrefixList(Vector list) {
        pendingContents = list;
    }

    public static void commitContentPrefixList() {
        contents = (Vector) pendingContents.clone();
    }
}
