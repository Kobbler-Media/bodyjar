package javax.tv.service.transport;

import javax.tv.service.SIChangeType;

public class BouquetChangeEvent extends TransportSIChangeEvent {
    public BouquetChangeEvent(BouquetCollection collection, SIChangeType type, Bouquet element) {
        super(collection, type, element);
    }

    public BouquetCollection getBouquetCollection() {
        return (BouquetCollection) getSource();
    }

    public Bouquet getBouquet() {
        return (Bouquet) getSIElement();
    }
}
