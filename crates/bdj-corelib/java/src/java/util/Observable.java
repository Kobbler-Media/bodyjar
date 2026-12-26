package java.util;

public class Observable {
    private boolean changed;
    private final Vector observers = new Vector();

    public Observable() {}

    public void addObserver(Observer o) {
        if (o == null) {
            throw new NullPointerException();
        }
        synchronized (observers) {
            if (!observers.contains(o)) {
                observers.addElement(o);
            }
        }
    }

    public void deleteObserver(Observer o) {
        observers.removeElement(o);
    }

    public void deleteObservers() {
        observers.removeAllElements();
    }

    public int countObservers() {
        return observers.size();
    }

    public void notifyObservers() {
        notifyObservers(null);
    }

    public void notifyObservers(Object arg) {
        Object[] told;
        synchronized (this) {
            if (!changed) {
                return;
            }
            told = observers.toArray();
            clearChanged();
        }
        for (int i = told.length - 1; i >= 0; i--) {
            ((Observer) told[i]).update(this, arg);
        }
    }

    protected synchronized void setChanged() {
        changed = true;
    }

    protected synchronized void clearChanged() {
        changed = false;
    }

    public synchronized boolean hasChanged() {
        return changed;
    }
}
