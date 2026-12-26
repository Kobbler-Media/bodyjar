package org.davic.resources;

public interface ResourceClient {
    boolean requestRelease(ResourceProxy proxy, Object clientData);
    void release(ResourceProxy proxy);
    void notifyRelease(ResourceProxy proxy);
}
