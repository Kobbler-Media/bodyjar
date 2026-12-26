package ixc;

import java.rmi.Remote;
import java.rmi.RemoteException;

public interface Greeter extends Remote {
    String greet(String name) throws RemoteException;

    int add(int left, int right) throws RemoteException;

    void refuse() throws RemoteException;
}
