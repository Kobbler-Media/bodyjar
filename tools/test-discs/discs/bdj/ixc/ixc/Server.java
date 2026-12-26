package ixc;

import org.dvb.io.ixc.IxcRegistry;

import testdisc.TestXlet;

/** Exports an object that the other xlet on the disc calls. */
public class Server extends TestXlet implements Greeter {
    protected void test() throws Exception {
        IxcRegistry.bind(context, "greeter", this);
        scene.setVisible(false);
    }

    public String greet(String name) {
        return "hello " + name;
    }

    public int add(int left, int right) {
        return left + right;
    }

    public void refuse() {
        throw new IllegalStateException("refused");
    }
}
