package org.dvb.application;

import java.util.Date;

public interface DVBHTMLProxy extends AppProxy {
    int LOADING = 6;
    int KILLED = 7;

    void prefetch();

    void startTrigger(Date date);

    void trigger(Date date, Object object);
}
