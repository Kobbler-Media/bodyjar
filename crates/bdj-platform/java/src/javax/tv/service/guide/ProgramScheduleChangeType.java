package javax.tv.service.guide;

public class ProgramScheduleChangeType extends javax.tv.service.SIChangeType {
    public static final ProgramScheduleChangeType CURRENT_PROGRAM_EVENT = new ProgramScheduleChangeType("CURRENT_PROGRAM_EVENT");

    protected ProgramScheduleChangeType(String name) {
        super(name);
    }
}
