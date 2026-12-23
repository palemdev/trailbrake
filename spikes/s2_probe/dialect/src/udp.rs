//! A datagram to ourselves, for multiplayer later.
use std::net::UdpSocket;
use std::time::Duration;
fn main() -> std::io::Result<()> {
    let one = UdpSocket::bind("127.0.0.1:0")?;
    let two = UdpSocket::bind("127.0.0.1:0")?;
    two.set_read_timeout(Some(Duration::from_secs(2)))?;
    one.send_to(&[1, 2, 3], two.local_addr()?)?;
    let mut buffer = [0; 16];
    let (count, from) = two.recv_from(&mut buffer)?;
    println!("{count} {:?} {}", &buffer[..count], from == one.local_addr()?);
    Ok(())
}
