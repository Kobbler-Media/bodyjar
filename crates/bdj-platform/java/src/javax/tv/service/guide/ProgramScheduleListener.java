package javax.tv.service.guide;

import javax.tv.service.SIChangeListener;

public interface ProgramScheduleListener extends SIChangeListener {
    void notifyChange(ProgramScheduleEvent programScheduleEvent);
}
