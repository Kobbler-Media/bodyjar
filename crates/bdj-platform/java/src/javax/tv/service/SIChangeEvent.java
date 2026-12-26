package javax.tv.service;

import java.util.EventObject;

public abstract class SIChangeEvent extends EventObject {
    private final SIChangeType type;
    private final SIElement element;

    public SIChangeEvent(Object source, SIChangeType type, SIElement element) {
        super(source);
        this.type = type;
        this.element = element;
    }

    public SIChangeType getChangeType() {
        return type;
    }

    public SIElement getSIElement() {
        return element;
    }

    public String toString() {
        return getClass().getName() + "[source=" + getSource() + ",type=" + type + ",element=" + element + "]";
    }
}
