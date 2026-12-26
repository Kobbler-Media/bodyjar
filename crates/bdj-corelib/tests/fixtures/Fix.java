package fix;

/** What the fixtures share: fact lines and the class of whatever a step throws. */
final class Fix {
    private Fix() {}

    interface Step {
        Object run() throws Exception;
    }

    static String of(Object... facts) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < facts.length; i++) {
            out.append(i == 0 ? "" : "|").append(facts[i]);
        }
        return out.toString();
    }

    static String thrown(Step step) {
        try {
            return "returned " + step.run();
        } catch (Throwable t) {
            return t.getClass().getName();
        }
    }

    static String bytes(byte[] b) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < b.length; i++) {
            out.append(i == 0 ? "" : ",").append(b[i]);
        }
        return out.toString();
    }
}
