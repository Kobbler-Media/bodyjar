package testdisc;

import java.awt.Component;

import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

import org.havi.ui.HScene;
import org.havi.ui.HSceneFactory;

/** Scene handling and lifecycle tracing shared by the test xlets; the work runs on its own thread. */
public abstract class TestXlet implements Xlet, Runnable {
    protected XletContext context;
    protected HScene scene;
    protected Board board;

    protected abstract void test() throws Exception;

    protected String title() {
        return Board.shortName(this);
    }

    /** What fills the scene; the trace board unless a test draws for itself. */
    protected Component content() {
        return board;
    }

    public void initXlet(XletContext context) throws XletStateChangeException {
        this.context = context;
        board = new Board(title());
        scene = HSceneFactory.getInstance().getDefaultHScene();
        scene.setLayout(null);
        Component content = content();
        if (content != null) {
            scene.add(content);
        }
        board.say("init");
    }

    public void startXlet() throws XletStateChangeException {
        board.say("start");
        scene.setVisible(true);
        scene.repaint();
        scene.requestFocus();
        new Thread(this, "test").start();
    }

    public void pauseXlet() {
        board.say("pause");
    }

    public void destroyXlet(boolean unconditional) throws XletStateChangeException {
        board.say("destroy");
        scene.setVisible(false);
        HSceneFactory.getInstance().dispose(scene);
    }

    public void run() {
        try {
            test();
            board.say("ready");
        } catch (Throwable problem) {
            board.fail("test", problem);
        }
    }
}
