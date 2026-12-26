package java.lang;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.HashSet;
import java.util.Set;

public class Runtime {
    private static final Runtime CURRENT = new Runtime();

    private final Set hooks = new HashSet();

    private Runtime() {}

    public static Runtime getRuntime() {
        return CURRENT;
    }

    public native int availableProcessors();

    public native long freeMemory();

    public native long totalMemory();

    public native long maxMemory();

    public void gc() {
        System.gc();
    }

    public void runFinalization() {
        System.runFinalization();
    }

    public static void runFinalizersOnExit(boolean value) {}

    public void traceInstructions(boolean on) {}

    public void traceMethodCalls(boolean on) {}

    public void exit(int status) {
        System.exit(status);
    }

    public void halt(int status) {
        System.exit(status);
    }

    /** Hooks are kept but never run: a disc cannot end the player, only be ended by it. */
    public void addShutdownHook(Thread hook) {
        if (hook.isAlive()) {
            throw new IllegalArgumentException("Hook already running");
        }
        synchronized (hooks) {
            if (!hooks.add(hook)) {
                throw new IllegalArgumentException("Hook previously registered");
            }
        }
    }

    public boolean removeShutdownHook(Thread hook) {
        if (hook == null) {
            throw new NullPointerException();
        }
        synchronized (hooks) {
            return hooks.remove(hook);
        }
    }

    public Process exec(String command) throws IOException {
        return exec(command, null, null);
    }

    public Process exec(String command, String[] environment) throws IOException {
        return exec(command, environment, null);
    }

    public Process exec(String command, String[] environment, File directory) throws IOException {
        if (command.length() == 0) {
            throw new IllegalArgumentException("Empty command");
        }
        String program = command.trim();
        int space = program.indexOf(' ');
        return exec(new String[] {space < 0 ? program : program.substring(0, space)}, environment, directory);
    }

    public Process exec(String[] command) throws IOException {
        return exec(command, null, null);
    }

    public Process exec(String[] command, String[] environment) throws IOException {
        return exec(command, environment, null);
    }

    public Process exec(String[] command, String[] environment, File directory) throws IOException {
        throw new IOException("Cannot run program \"" + command[0] + "\": error=13, Permission denied");
    }

    public void load(String path) {
        System.load(path);
    }

    public void loadLibrary(String name) {
        System.loadLibrary(name);
    }

    public InputStream getLocalizedInputStream(InputStream in) {
        return in;
    }

    public OutputStream getLocalizedOutputStream(OutputStream out) {
        return out;
    }
}
