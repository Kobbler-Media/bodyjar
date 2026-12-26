package awt;

import java.awt.Font;
import java.net.URL;
import javax.tv.xlet.*;
import org.dvb.ui.FontFactory;
import org.dvb.ui.FontNotAvailableException;
import org.havi.ui.HSceneFactory;

/** Asks font factories for faces and prints how wide each one sets a word. */
public class FontXlet implements Xlet {
    private static final Object[][] REQUESTS = {
        {"Body", 0, 40}, {"Body", 1, 40}, {"Body", 0, 10}, {"Body", 2, 40}, {"R&D", 0, 40},
        {"Liberation Mono", 0, 40}, {"Liberation Sans", 1, 40}, {"Liberation Sans", 2, 40},
        {"Liberation Sans Bold", 0, 40},
    };

    public void initXlet(XletContext c) {}
    public void pauseXlet() {}
    public void destroyXlet(boolean b) {}

    public void startXlet() {
        try {
            show("disc", new FontFactory());
            show("file", new FontFactory(new URL("file:/bd/BDMV/AUXDATA/00001.ttc")));
        } catch (Throwable t) {
            System.out.println("failed " + t);
        }
        System.out.println("ready");
    }

    private static void show(String from, FontFactory factory) throws Exception {
        for (Object[] request : REQUESTS) {
            String name = (String) request[0];
            int style = (Integer) request[1], size = (Integer) request[2];
            String result;
            try {
                Font font = factory.createFont(name, style, size);
                result = "" + HSceneFactory.getInstance().getDefaultHScene().getFontMetrics(font)
                    .stringWidth("Width");
            } catch (Exception e) {
                result = e instanceof FontNotAvailableException ? "none" : e.toString();
            }
            System.out.println(from + " " + name + " " + style + " " + size + ": " + result);
        }
    }
}
