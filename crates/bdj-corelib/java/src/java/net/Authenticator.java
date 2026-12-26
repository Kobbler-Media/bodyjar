package java.net;

/** Asked only by those who call it: there are no connections to authenticate. */
public abstract class Authenticator {
    private static Authenticator installed;

    private String host;
    private InetAddress site;
    private int port;
    private String protocol;
    private String prompt;
    private String scheme;

    public static synchronized void setDefault(Authenticator authenticator) {
        installed = authenticator;
    }

    public static PasswordAuthentication requestPasswordAuthentication(InetAddress site, int port, String protocol,
            String prompt, String scheme) {
        return requestPasswordAuthentication(null, site, port, protocol, prompt, scheme);
    }

    public static synchronized PasswordAuthentication requestPasswordAuthentication(String host, InetAddress site,
            int port, String protocol, String prompt, String scheme) {
        Authenticator asked = installed;
        if (asked == null) {
            return null;
        }
        asked.host = host;
        asked.site = site;
        asked.port = port;
        asked.protocol = protocol;
        asked.prompt = prompt;
        asked.scheme = scheme;
        return asked.getPasswordAuthentication();
    }

    protected PasswordAuthentication getPasswordAuthentication() {
        return null;
    }

    protected final String getRequestingHost() {
        return host;
    }

    protected final InetAddress getRequestingSite() {
        return site;
    }

    protected final int getRequestingPort() {
        return port;
    }

    protected final String getRequestingProtocol() {
        return protocol;
    }

    protected final String getRequestingPrompt() {
        return prompt;
    }

    protected final String getRequestingScheme() {
        return scheme;
    }
}
