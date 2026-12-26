package registers;

import javax.media.Player;

import org.bluray.system.RegisterAccess;

import testdisc.Film;
import testdisc.TestXlet;

/** General and player status registers, before and during playback. */
public class Registers extends TestXlet {
    private static String language(int code) {
        return "" + (char) (code >> 16 & 255) + (char) (code >> 8 & 255) + (char) (code & 255);
    }

    private void refused(String what, Runnable action) {
        try {
            action.run();
            board.say(what + " accepted");
        } catch (IllegalArgumentException expected) {
            board.say(what + " refused");
        }
    }

    protected void test() throws Exception {
        final RegisterAccess registers = RegisterAccess.getInstance();
        registers.setGPR(0, 1234);
        registers.setGPR(4095, -1);
        board.say("gpr " + registers.getGPR(0) + " " + Integer.toHexString(registers.getGPR(4095)));
        refused("gpr 4096", new Runnable() {
            public void run() {
                registers.setGPR(4096, 1);
            }
        });
        refused("psr 128", new Runnable() {
            public void run() {
                registers.getPSR(128);
            }
        });
        board.say("title " + registers.getPSR(RegisterAccess.PSR_TITLE_NR));
        board.say("audio " + language(registers.getPSR(RegisterAccess.PSR_LANG_CODE_AUDIO)));
        board.say("menu " + language(registers.getPSR(RegisterAccess.PSR_MENU_DESCR_LANG_CODE)));
        Player player = Film.open(1);
        player.start();
        Thread.sleep(1500);
        board.say("playlist " + registers.getPSR(RegisterAccess.PSR_PLAYLIST_ID));
        board.say("item " + registers.getPSR(RegisterAccess.PSR_PLAYITEM_ID));
        board.say("angle " + registers.getPSR(RegisterAccess.PSR_ANGLE_NR));
        int before = registers.getPSR(RegisterAccess.PSR_PRES_TIME);
        Thread.sleep(700);
        board.say("time moves " + (registers.getPSR(RegisterAccess.PSR_PRES_TIME) > before));
    }
}
