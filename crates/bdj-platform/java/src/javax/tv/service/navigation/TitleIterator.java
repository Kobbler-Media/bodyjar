package javax.tv.service.navigation;

import java.util.NoSuchElementException;
import javax.tv.service.Service;

/** Walks over the titles of a list; the position lies between two of them. */
final class TitleIterator implements ServiceIterator {
    private final Service[] titles;
    private int position;

    TitleIterator(Service[] titles) {
        this.titles = titles;
    }

    private Service at(int index) {
        if (index < 0 || index >= titles.length) throw new NoSuchElementException("no title at " + index);
        return titles[index];
    }

    public Service nextService() {
        Service next = at(position);
        position++;
        return next;
    }

    public Service previousService() {
        Service previous = at(position - 1);
        position--;
        return previous;
    }

    public boolean hasNext() {
        return position != titles.length;
    }

    public boolean hasPrevious() {
        return position != 0;
    }

    public void toBeginning() {
        position = 0;
    }

    public void toEnd() {
        position = titles.length;
    }
}
