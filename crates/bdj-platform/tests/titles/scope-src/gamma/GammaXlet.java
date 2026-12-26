import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

// A third app with the same class names as alpha and beta.
public class GammaXlet implements Xlet {

    public void initXlet(XletContext context) throws XletStateChangeException {
        System.out.println("gamma-hj=" + hj.markReached());
        System.out.println("gamma-ai=" + ai.markReached());
    }

    public void startXlet() throws XletStateChangeException {
        System.out.println("gamma-start=" + hj.markReached());
        System.out.println("gamma-start-ai=" + ai.markReached());
    }

    public void pauseXlet() {
        System.out.println("gamma-pause=" + hj.markReached());
        System.out.println("gamma-pause-ai=" + ai.markReached());
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("gamma-destroy=" + hj.markReached());
        System.out.println("gamma-destroy-ai=" + ai.markReached());
    }
}
