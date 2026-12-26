package titles;

import java.awt.event.KeyEvent;
import java.awt.event.KeyListener;

import javax.tv.locator.Locator;
import javax.tv.service.SIManager;
import javax.tv.service.selection.ServiceContextFactory;

import org.bluray.net.BDLocator;
import org.bluray.system.RegisterAccess;
import org.bluray.ti.Title;
import org.bluray.ti.selection.TitleContext;

import testdisc.TestXlet;

/** One class behind every title: arrows jump between titles, general registers remember the visits. */
public class Titles extends TestXlet implements KeyListener {
    private int number;

    protected void test() throws Exception {
        RegisterAccess registers = RegisterAccess.getInstance();
        number = registers.getPSR(RegisterAccess.PSR_TITLE_NR);
        registers.setGPR(20, registers.getGPR(20) + 1);
        board.say("title " + number + " visit " + registers.getGPR(20));
        scene.addKeyListener(this);
        scene.requestFocus();
    }

    private void go(int title) {
        try {
            TitleContext titles = (TitleContext) ServiceContextFactory.getInstance().getServiceContext(context);
            Locator locator = new BDLocator("bd://" + title);
            Title target = (Title) SIManager.createInstance().getService(locator);
            board.say("go " + title);
            titles.start(target, true);
        } catch (Exception problem) {
            board.fail("go " + title, problem);
        }
    }

    public void keyPressed(KeyEvent event) {
        switch (event.getKeyCode()) {
            case KeyEvent.VK_RIGHT: go(number % 3 + 1); break;
            case KeyEvent.VK_LEFT: go(0); break;
            default: break;
        }
    }

    public void keyReleased(KeyEvent event) {
    }

    public void keyTyped(KeyEvent event) {
    }
}
