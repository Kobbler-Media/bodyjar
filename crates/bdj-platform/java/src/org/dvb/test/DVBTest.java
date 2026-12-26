package org.dvb.test;

import java.io.IOException;

/** Test reports, printed to the console. */
public class DVBTest {
    public static final int PASS = 0;
    public static final int FAIL = -1;
    public static final int OPTION_UNSUPPORTED = -2;
    public static final int HUMAN_INTERVENTION = -3;
    public static final int UNRESOLVED = -4;
    public static final int UNTESTED = -5;

    private DVBTest() {
    }

    private static void report(String kind, String id, String text) {
        System.out.println("DVBTest " + kind + " " + id + ": " + text);
    }

    public static void log(String id, String message) throws IOException {
        report("log", id, message);
    }

    public static void log(String id, int number) throws IOException {
        report("log", id, Integer.toString(number));
    }

    public static void terminate(String id, int condition) throws IOException {
        report("end", id, condition == PASS ? "passed" : "condition " + condition);
    }

    public static void prompt(String id, int controlCode, String message) throws IOException {
        report("prompt", id, message + " (" + controlCode + ")");
    }
}
