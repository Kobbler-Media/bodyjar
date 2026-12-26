package java.security.interfaces;

import java.security.InvalidParameterException;
import java.security.SecureRandom;

public interface DSAKeyPairGenerator {
    void initialize(DSAParams params, SecureRandom random) throws InvalidParameterException;

    void initialize(int modlen, boolean genParams, SecureRandom random) throws InvalidParameterException;
}
