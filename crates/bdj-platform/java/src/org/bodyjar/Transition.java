package org.bodyjar;

/** A state an application is to reach, and whether it got there. */
abstract class Transition {
    static final int PENDING = -1;
    static final int MISSED = 0;
    static final int REACHED = 1;

    final int goal;
    private int outcome = PENDING;

    Transition(int goal) {
        this.goal = goal;
    }

    /** False if the application is in no state to do this. */
    abstract boolean attempt() throws Throwable;

    synchronized void settle(boolean reached) {
        outcome = reached ? REACHED : MISSED;
        notifyAll();
    }

    /** Waits at most once, so a notification for nothing shortens the wait but cannot prolong it. */
    synchronized int outcomeWithin(long millis) throws InterruptedException {
        if (outcome == PENDING) wait(millis);
        return outcome;
    }
}
