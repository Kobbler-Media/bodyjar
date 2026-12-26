package ixc;

import java.rmi.NotBoundException;

import org.dvb.io.ixc.IxcRegistry;

import testdisc.Board;
import testdisc.TestXlet;

/** Finds the server xlet's object and calls it across the application boundary. */
public class Client extends TestXlet {
    protected void test() throws Exception {
        Greeter greeter = null;
        for (int i = 0; i < 100 && greeter == null; i++) {
            try {
                greeter = (Greeter) IxcRegistry.lookup(context, "/7fff0001/4001/greeter");
            } catch (NotBoundException notYet) {
                Thread.sleep(50);
            }
        }
        board.say("found " + (greeter != null));
        board.say(greeter.greet("client"));
        board.say("sum " + greeter.add(40, 2));
        try {
            greeter.refuse();
            board.say("refuse returned");
        } catch (Exception problem) {
            board.say("refuse threw " + Board.shortName(problem));
        }
        board.say("names " + IxcRegistry.list(context).length);
    }
}
