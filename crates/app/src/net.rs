//! Adresse du poste sur le réseau local, pour le jumelage de l'iPad.

use std::net::{IpAddr, UdpSocket};

/// Adresse utilisable depuis un autre appareil du réseau local, ou `None`.
///
/// Méthode : une prise UDP « connectée » à une adresse de documentation (RFC 5737, aucune donnée
/// n'est envoyée : `connect` sur UDP ne fait que choisir l'itinéraire) ; l'adresse locale de la
/// prise est celle de l'interface qui sortirait vers le réseau. Sans itinéraire (hors ligne),
/// `None`.
pub fn lan_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    usable(socket.local_addr().ok()?.ip())
}

/// Écarte les adresses inutilisables par un autre appareil : non spécifiée, de bouclage, ou
/// locale au lien (169.254.x.x / fe80::).
pub fn usable(ip: IpAddr) -> Option<IpAddr> {
    let bad = match ip {
        IpAddr::V4(v4) => v4.is_unspecified() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_unspecified() || v6.is_loopback() || (v6.segments()[0] & 0xffc0) == 0xfe80,
    };
    (!bad).then_some(ip)
}
