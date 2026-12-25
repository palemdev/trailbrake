//! Addresses as the sockets have them, and as the host has them.
//!
//! A link-local IPv6 address, `fe80::…`, only means something together with the network card that it belongs to. Its bytes
//! from the third to the sixth are always 0, so that number goes there, and with it into what the host compares.

use std::net::{Ipv6Addr, SocketAddrV6};

use host::Address;

fn is_link_local(ip: &[u8; 16]) -> bool {
    ip[0] == 0xfe && ip[1] & 0xc0 == 0x80
}

pub fn of(address: &SocketAddrV6) -> Address {
    let mut ip = address.ip().octets();
    if is_link_local(&ip) {
        ip[2..6].copy_from_slice(&address.scope_id().to_be_bytes());
    }
    Address { ip, port: address.port() }
}

pub fn to(address: &Address) -> SocketAddrV6 {
    let mut ip = address.ip;
    let mut card = [0; 4];
    if is_link_local(&ip) {
        card.swap_with_slice(&mut ip[2..6]);
    }
    SocketAddrV6::new(Ipv6Addr::from(ip), address.port, 0, u32::from_be_bytes(card))
}

/// For the log.
pub fn written(address: &Address) -> String {
    let address = to(address);
    match address.ip().to_ipv4_mapped() {
        Some(four) => format!("{four}:{}", address.port()),
        None => format!("{address}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_look_as_usual() {
        let mut ip = [0; 16];
        ip[15] = 1;
        assert_eq!(written(&Address { ip, port: 5 }), "[::1]:5");
        (ip[10], ip[11], ip[12]) = (255, 255, 10);
        assert_eq!(written(&Address { ip, port: 5 }), "10.0.0.1:5");
    }

    #[test]
    fn answers_go_out_by_the_same_card() {
        for (text, card) in [("fe80::12:3456", 7), ("2001:db8:1:2::9", 0), ("::ffff:10.0.0.1", 0)] {
            let from = SocketAddrV6::new(text.parse().unwrap(), 47800, 0, card);
            assert_eq!(to(&of(&from)), from);
        }
        let near = |card| of(&SocketAddrV6::new("fe80::1".parse().unwrap(), 5, 0, card));
        assert!(near(1) != near(2));
        assert_eq!(written(&near(4)), "[fe80::1%4]:5");
    }
}
