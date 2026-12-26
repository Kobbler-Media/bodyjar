package exec;

/** Threads that wait on different objects. */
public class Waiting {
    static final Waiting QUIET = new Waiting();
    static final Waiting BUSY = new Waiting();
    static boolean parked;
    static boolean released;

    private int turn;

    /** Wait until {@link #release}, however busy the others are. */
    static int idle() throws InterruptedException {
        synchronized (QUIET) {
            parked = true;
            while (!released) {
                QUIET.wait();
            }
            return 1;
        }
    }

    static int isIdle() {
        synchronized (QUIET) {
            return parked ? 1 : 0;
        }
    }

    static int release() {
        synchronized (QUIET) {
            released = true;
            QUIET.notifyAll();
            return 1;
        }
    }

    /** Take turns with the other player. */
    static int play(int me, int players, int rounds) throws InterruptedException {
        int played = 0;
        for (int i = 0; i < rounds; i++) {
            synchronized (BUSY) {
                while (BUSY.turn != me) {
                    BUSY.wait();
                }
                BUSY.turn = (me + 1) % players;
                BUSY.notifyAll();
                played++;
            }
        }
        return played;
    }
}
