package plug;

import java.io.IOException;
import java.io.InputStream;
import loading.Greeter;

public class Plug implements Greeter {
    public String greet() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < Helper.WORDS.length; i++) out.append(Helper.WORDS[i]).append(' ');
        InputStream in = getClass().getResourceAsStream("note.txt");
        try {
            return out.append(in == null ? -1 : in.read()).toString();
        } catch (IOException e) {
            return e.toString();
        }
    }
}
