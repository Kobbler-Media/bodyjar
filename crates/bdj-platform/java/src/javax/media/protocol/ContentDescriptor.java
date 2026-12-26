package javax.media.protocol;

public class ContentDescriptor {
    public static final String CONTENT_UNKNOWN = "UnknownContent";

    private final String cdName;

    public ContentDescriptor(String cdName) {
        this.cdName = cdName;
    }

    public String getContentType() {
        return cdName;
    }

    public static final String mimeTypeToPackageName(String mimeType) {
        StringBuffer name = new StringBuffer();
        for (int i = 0; i < mimeType.length(); i++) {
            char c = Character.toLowerCase(mimeType.charAt(i));
            name.append(c == '/' ? '.' : Character.isLetterOrDigit(c) ? c : '_');
        }
        return name.toString();
    }
}
