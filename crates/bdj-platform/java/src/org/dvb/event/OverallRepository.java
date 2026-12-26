package org.dvb.event;

public class OverallRepository extends UserEventRepository {
    public OverallRepository() {
        this("OverallRepository");
    }

    public OverallRepository(String name) {
        super(name);
        addAllArrowKeys();
        addAllColourKeys();
        addAllNumericKeys();
    }
}
