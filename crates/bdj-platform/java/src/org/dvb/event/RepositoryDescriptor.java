package org.dvb.event;

import org.davic.resources.ResourceClient;
import org.davic.resources.ResourceProxy;

public class RepositoryDescriptor implements ResourceProxy {
    private final ResourceClient client;
    private final String name;

    public RepositoryDescriptor(ResourceClient client, String name) {
        this.client = client;
        this.name = name;
    }

    public ResourceClient getClient() {
        return client;
    }

    public String getName() {
        return name;
    }
}
