package java.security;

public interface DomainCombiner {
    ProtectionDomain[] combine(ProtectionDomain[] current, ProtectionDomain[] assigned);
}
