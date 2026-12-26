package javax.tv.service.transport;

import javax.tv.service.SIChangeListener;

public interface BouquetChangeListener extends SIChangeListener {
    void notifyChange(BouquetChangeEvent bouquetChangeEvent);
}
