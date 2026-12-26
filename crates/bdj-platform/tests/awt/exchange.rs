use crate::driver::{expect, launch};
use crate::support::harness;

const XLET: &str = "awt/ExchangeXlet";

#[test]
fn bound_objects_reach_other_applications_until_their_owner_ends() {
    let mut h = harness();
    let server = launch(&mut h, XLET, "serve", 2);
    for line in ["java.rmi.AlreadyBoundException", "java.rmi.NotBoundException", "no name"] {
        expect(&mut h, line);
    }
    launch(&mut h, XLET, "use", 3);
    for line in ["listed 1", "bad path", "answer hello you"] {
        expect(&mut h, line);
    }
    h.release_app(server);
    launch(&mut h, XLET, "use", 4);
    for line in ["listed 0", "lookup java.rmi.NotBoundException"] {
        expect(&mut h, line);
    }
}
