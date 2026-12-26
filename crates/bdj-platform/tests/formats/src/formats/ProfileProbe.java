package formats;

// Prints the requested registers and which storage roots are open.

import org.bluray.storage.StorageManager;
import org.bluray.system.RegisterAccess;

final class ProfileProbe {

    private ProfileProbe() {
    }

    static void run(String pfx, int[] psrNumbers) {
        System.out.println(pfx + ":start");
        for (int n : psrNumbers) {
            int v = RegisterAccess.getInstance().getPSR(n);
            System.out.println(pfx + ":psr" + n + ":" + Integer.toHexString(v));
        }
        try {
            System.out.println(pfx + ":local:" + StorageManager.getLocalStoragePath());
        } catch (Throwable t) {
            System.out.println(pfx + ":local:" + t.getClass().getName());
        }
        try {
            System.out.println(pfx + ":persistent:" + StorageManager.getPersistentStoragePath());
        } catch (Throwable t) {
            System.out.println(pfx + ":persistent:" + t.getClass().getName()
                + ":" + t.getMessage());
        }
        System.out.println(pfx + ":done");
    }
}