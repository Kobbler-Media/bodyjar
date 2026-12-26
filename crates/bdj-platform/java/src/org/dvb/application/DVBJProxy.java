package org.dvb.application;

public interface DVBJProxy extends AppProxy {
    int LOADED = 5;

    void load();

    void init();
}
