package javax.tv.service.guide;

import javax.tv.service.SIChangeEvent;
import javax.tv.service.SIChangeType;

public class ProgramScheduleEvent extends SIChangeEvent {
    public ProgramScheduleEvent(ProgramSchedule schedule, SIChangeType type, ProgramEvent event) {
        super(schedule, type, event);
    }

    public ProgramSchedule getProgramSchedule() {
        return (ProgramSchedule) getSource();
    }

    public ProgramEvent getProgramEvent() {
        return (ProgramEvent) getSIElement();
    }
}
