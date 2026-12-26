package javax.tv.service;

public interface SIRequestor {
    void notifySuccess(SIRetrievable[] sIRetrievable);

    void notifyFailure(SIRequestFailureType sIRequestFailureType);
}
