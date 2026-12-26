package profiles;

// Prints the player profile register and which storage roots are open.

import org.bluray.storage.StorageManager;
import org.bluray.system.RegisterAccess;

final class ProfileProbe {

    private ProfileProbe() {
    }

    static void run(String pfx) {
        System.out.println(pfx + ":start");
        int psr31 = RegisterAccess.getInstance().getPSR(31);
        System.out.println(pfx + ":psr31:" + Integer.toHexString(psr31));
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