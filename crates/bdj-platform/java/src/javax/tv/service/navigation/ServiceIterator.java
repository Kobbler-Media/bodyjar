package javax.tv.service.navigation;

import javax.tv.service.Service;

public interface ServiceIterator {
    void toBeginning();

    void toEnd();

    Service nextService();

    Service previousService();

    boolean hasNext();

    boolean hasPrevious();
}
