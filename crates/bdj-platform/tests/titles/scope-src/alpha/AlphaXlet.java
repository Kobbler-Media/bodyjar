import javax.tv.xlet.Xlet;
import javax.tv.xlet.XletContext;
import javax.tv.xlet.XletStateChangeException;

// Every app has its own hj and ai classes; each must resolve its own, even after other apps start.
public class AlphaXlet implements Xlet {

    public void initXlet(XletContext context) throws XletStateChangeException {
        System.out.println("alpha-hj=" + hj.markReached());
        System.out.println("alpha-ai=" + ai.markReached());
    }

    public void startXlet() throws XletStateChangeException {
        System.out.println("alpha-start=" + hj.markReached());
        System.out.println("alpha-start-ai=" + ai.markReached());
    }

    public void pauseXlet() {
        System.out.println("alpha-pause=" + hj.markReached());
        System.out.println("alpha-pause-ai=" + ai.markReached());
    }

    public void destroyXlet(boolean force) throws XletStateChangeException {
        System.out.println("alpha-destroy=" + hj.markReached());
        System.out.println("alpha-destroy-ai=" + ai.markReached());
    }
}
