package java.util.regex;

public class PatternSyntaxException extends IllegalArgumentException {
    private static final long serialVersionUID = -3864639126226059218L;

    private final String desc;
    private final String pattern;
    private final int index;

    public PatternSyntaxException(String desc, String regex, int index) {
        this.desc = desc;
        pattern = regex;
        this.index = index;
    }

    public int getIndex() {
        return index;
    }

    public String getDescription() {
        return desc;
    }

    public String getPattern() {
        return pattern;
    }

    public String getMessage() {
        StringBuffer out = new StringBuffer(desc);
        if (index >= 0) {
            out.append(" near index ").append(index);
        }
        out.append('\n').append(pattern);
        if (index >= 0 && pattern != null && index < pattern.length()) {
            out.append('\n');
            for (int i = 0; i < index; i++) {
                out.append(' ');
            }
            out.append('^');
        }
        return out.toString();
    }
}
