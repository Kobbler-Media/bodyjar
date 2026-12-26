package java.lang;

import java.io.FileDescriptor;
import java.net.InetAddress;
import java.security.AccessController;
import java.security.Permission;

/** Permits everything; a subclass that overrides {@link #checkPermission(Permission)} can refuse. */
public class SecurityManager {
    protected boolean inCheck;

    public SecurityManager() {}

    private void check(String target) {
        checkPermission(new RuntimePermission(target));
    }

    public void checkPermission(Permission permission) {
        if (permission == null) {
            throw new NullPointerException("permission can't be null");
        }
    }

    public void checkPermission(Permission permission, Object context) {
        checkPermission(permission);
    }

    public boolean getInCheck() {
        return inCheck;
    }

    public Object getSecurityContext() {
        return AccessController.getContext();
    }

    public ThreadGroup getThreadGroup() {
        return Thread.currentThread().getThreadGroup();
    }

    protected Class[] getClassContext() {
        return new Class[0];
    }

    protected int classDepth(String name) {
        return -1;
    }

    protected int classLoaderDepth() {
        return -1;
    }

    protected ClassLoader currentClassLoader() {
        return null;
    }

    protected Class currentLoadedClass() {
        return null;
    }

    protected boolean inClass(String name) {
        return false;
    }

    protected boolean inClassLoader() {
        return false;
    }

    public void checkAccept(String host, int port) {
        host.length();
    }

    public void checkAccess(Thread t) {
        t.getName();
    }

    public void checkAccess(ThreadGroup g) {
        g.getName();
    }

    public void checkAwtEventQueueAccess() {}

    public void checkConnect(String host, int port) {
        host.length();
    }

    public void checkConnect(String host, int port, Object context) {
        checkConnect(host, port);
    }

    public void checkCreateClassLoader() {
        check("createClassLoader");
    }

    public void checkDelete(String file) {
        file.length();
    }

    public void checkExec(String command) {
        command.length();
    }

    public void checkExit(int status) {
        check("exitVM");
    }

    public void checkLink(String library) {
        check("loadLibrary." + library.toString());
    }

    public void checkListen(int port) {}

    public void checkMemberAccess(Class type, int which) {
        type.getName();
    }

    public void checkMulticast(InetAddress address) {}

    public void checkMulticast(InetAddress address, byte ttl) {}

    public void checkPackageAccess(String name) {
        name.length();
    }

    public void checkPackageDefinition(String name) {
        name.length();
    }

    public void checkPrintJobAccess() {
        check("queuePrintJob");
    }

    public void checkPropertiesAccess() {}

    public void checkPropertyAccess(String key) {
        if (key.length() == 0) {
            throw new IllegalArgumentException("key can't be empty");
        }
    }

    public void checkRead(FileDescriptor fd) {
        check("readFileDescriptor");
    }

    public void checkRead(String file) {
        file.length();
    }

    public void checkRead(String file, Object context) {
        checkRead(file);
    }

    public void checkSecurityAccess(String target) {
        target.length();
    }

    public void checkSetFactory() {
        check("setFactory");
    }

    public void checkSystemClipboardAccess() {}

    public boolean checkTopLevelWindow(Object window) {
        window.getClass();
        return true;
    }

    public void checkWrite(FileDescriptor fd) {
        check("writeFileDescriptor");
    }

    public void checkWrite(String file) {
        file.length();
    }
}
