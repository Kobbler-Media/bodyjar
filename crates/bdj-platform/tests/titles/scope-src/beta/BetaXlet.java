import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

// Same class names as the alpha app; each must resolve its own.
public class BetaXlet implements Xlet {

    public void initXlet(XletContext context) throws XletStateChangeException {
        System.out.println("beta-hj=" + hj.markReached());
        System.out.println("beta-ai=" + ai.markReached());
    }

    public void startXlet() throws XletStateChangeException {
        System.out.println("beta-start=" + hj.markReached());
        System.out.println("beta-start-ai=" + ai.markReached());
    }

    public void pauseXlet() {
        System.out.println("beta-pause=" + hj.markReached());
        System.out.println("beta-pause-ai=" + ai.markReached());
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("beta-destroy=" + hj.markReached());
        System.out.println("beta-destroy-ai=" + ai.markReached());
    }
}
