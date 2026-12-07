use std::io::ErrorKind;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

pub const PORT: u16 = 38899;

#[derive(Clone, Debug)]
pub struct Pilot {
    pub mac: String,
    pub power: bool,
    pub brightness: i32,
    pub scene_id: i32,
    pub rssi: i32,
    pub r: i32,
    pub g: i32,
    pub b: i32,
    pub kelvin: i32,
    pub cold: i32,
    pub warm: i32,
}

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub module_name: String,
    pub fw_version: String,
    pub home_id: String,
    pub room_id: String,
}

#[derive(Clone, Debug)]
pub struct Device {
    pub ip: String,
    pub pilot: Pilot,
    pub system: SystemInfo,
}

pub struct Client {
    sock: UdpSocket,
}

impl Client {
    pub fn new() -> Result<Self, String> {
        let sock = UdpSocket::bind("0.0.0.0:0").map_err(|err| err.to_string())?;
        sock.set_broadcast(true).map_err(|err| err.to_string())?;
        Ok(Self { sock })
    }

    pub fn discover(&self, known: &[Ipv4Addr]) -> Vec<Device> {
        let pilot = json!({"method": "getPilot", "params": {}});
        let registration = json!({
            "method": "registration",
            "params": {
                "phoneMac": "AAAAAAAAAAAA",
                "register": false,
                "phoneIp": "1.1.1.1",
                "id": "1"
            }
        });

        for ip in targets(known) {
            self.send(ip, &pilot);
            self.send(ip, &registration);
        }

        self.collect(Duration::from_millis(1600))
            .into_iter()
            .filter_map(|(ip, seen)| {
                let pilot = match seen {
                    Some(pilot) => pilot,
                    None => parse_pilot(&self.get_pilot_value(ip).ok()?)?,
                };
                Some(Device {
                    ip: ip.to_string(),
                    pilot,
                    system: SystemInfo::default(),
                })
            })
            .collect()
    }

    pub fn describe(&self, ip: Ipv4Addr) -> Option<Device> {
        let value = self.get_pilot_value(ip).ok()?;
        let pilot = parse_pilot(&value)?;
        let system = self
            .roundtrip(
                ip,
                &json!({"method": "getSystemConfig", "params": {}}),
                Duration::from_millis(800),
            )
            .map(|value| parse_system(&value))
            .unwrap_or_default();
        Some(Device {
            ip: ip.to_string(),
            pilot,
            system,
        })
    }

    pub fn system_of(&self, ip: Ipv4Addr) -> Result<SystemInfo, String> {
        let value = self.roundtrip(
            ip,
            &json!({"method": "getSystemConfig", "params": {}}),
            Duration::from_millis(800),
        )?;
        Ok(parse_system(&value))
    }

    pub fn set_pilot(&self, ip: Ipv4Addr, params: Value) -> Result<Pilot, String> {
        let value = self.roundtrip(
            ip,
            &json!({"method": "setPilot", "params": params}),
            Duration::from_millis(1200),
        )?;
        if value.get("error").is_some() {
            return Err("The bulb rejected the change".into());
        }
        let fresh = self.get_pilot_value(ip)?;
        parse_pilot(&fresh).ok_or_else(|| "The bulb returned an unexpected response".into())
    }

    fn get_pilot_value(&self, ip: Ipv4Addr) -> Result<Value, String> {
        self.roundtrip(
            ip,
            &json!({"method": "getPilot", "params": {}}),
            Duration::from_millis(1200),
        )
    }

    fn roundtrip(&self, ip: Ipv4Addr, body: &Value, timeout: Duration) -> Result<Value, String> {
        self.send(ip, body);
        self.recv_from(ip, timeout)
    }

    fn send(&self, ip: Ipv4Addr, body: &Value) {
        let bytes = serde_json::to_vec(body).unwrap_or_default();
        let _ = self.sock.send_to(&bytes, SocketAddrV4::new(ip, PORT));
    }

    fn recv_from(&self, ip: Ipv4Addr, timeout: Duration) -> Result<Value, String> {
        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; 4096];
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            self.sock
                .set_read_timeout(Some(remaining.max(Duration::from_millis(1))))
                .map_err(|err| err.to_string())?;
            match self.sock.recv_from(&mut buf) {
                Ok((size, src)) => {
                    if src.ip() != std::net::IpAddr::V4(ip) {
                        continue;
                    }
                    let Ok(value) = serde_json::from_slice::<Value>(&buf[..size]) else {
                        continue;
                    };
                    if value.get("error").is_some() && value.get("result").is_none() {
                        return Err("The bulb rejected the request".into());
                    }
                    if value.get("result").is_some() {
                        return Ok(value);
                    }
                }
                Err(err) if is_timeout(&err) => {
                    return Err("The bulb did not respond".into());
                }
                Err(err) => return Err(err.to_string()),
            }
        }
        Err("The bulb did not respond".into())
    }

    fn collect(&self, wait: Duration) -> Vec<(Ipv4Addr, Option<Pilot>)> {
        let deadline = Instant::now() + wait;
        let mut found: Vec<(Ipv4Addr, Option<Pilot>)> = Vec::new();
        let mut buf = [0u8; 4096];
        while Instant::now() < deadline {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if self
                .sock
                .set_read_timeout(Some(remaining.max(Duration::from_millis(1))))
                .is_err()
            {
                break;
            }
            match self.sock.recv_from(&mut buf) {
                Ok((size, src)) => {
                    let std::net::IpAddr::V4(ip) = src.ip() else {
                        continue;
                    };
                    let Ok(value) = serde_json::from_slice::<Value>(&buf[..size]) else {
                        continue;
                    };
                    if value.get("result").is_none() {
                        continue;
                    }
                    let pilot = parse_pilot(&value);
                    if let Some(slot) = found.iter_mut().find(|(seen, _)| *seen == ip) {
                        if slot.1.is_none() && pilot.is_some() {
                            slot.1 = pilot;
                        }
                    } else {
                        found.push((ip, pilot));
                    }
                }
                Err(_) => break,
            }
        }
        found
    }
}

fn targets(known: &[Ipv4Addr]) -> Vec<Ipv4Addr> {
    let mut out = Vec::new();
    for ip in known {
        if !out.contains(ip) {
            out.push(*ip);
        }
    }
    if let Ok(list) = if_addrs::get_if_addrs() {
        for iface in list {
            let if_addrs::IfAddr::V4(addr) = iface.addr else {
                continue;
            };
            if addr.ip.is_loopback() {
                continue;
            }
            if let Some(broadcast) = addr.broadcast {
                if !out.contains(&broadcast) {
                    out.push(broadcast);
                }
            }
        }
    }
    if !out.contains(&Ipv4Addr::BROADCAST) {
        out.push(Ipv4Addr::BROADCAST);
    }
    out
}

pub fn parse_pilot(value: &Value) -> Option<Pilot> {
    let result = value.get("result")?;
    if result.get("state").is_none()
        && result.get("dimming").is_none()
        && result.get("sceneId").is_none()
    {
        return None;
    }
    Some(Pilot {
        mac: json_string(result, "mac"),
        power: json_bool(result, "state").unwrap_or(false),
        brightness: json_i32(result, "dimming").unwrap_or(100).clamp(1, 100),
        scene_id: json_i32(result, "sceneId").unwrap_or(0),
        rssi: json_i32(result, "rssi").unwrap_or(0),
        r: json_i32(result, "r").unwrap_or(0).clamp(0, 255),
        g: json_i32(result, "g").unwrap_or(0).clamp(0, 255),
        b: json_i32(result, "b").unwrap_or(0).clamp(0, 255),
        kelvin: json_i32(result, "temp").unwrap_or(0).clamp(0, 10000),
        cold: json_i32(result, "c").unwrap_or(0).clamp(0, 255),
        warm: json_i32(result, "w").unwrap_or(0).clamp(0, 255),
    })
}

pub fn parse_system(value: &Value) -> SystemInfo {
    let Some(result) = value.get("result") else {
        return SystemInfo::default();
    };
    SystemInfo {
        module_name: json_string(result, "moduleName"),
        fw_version: json_string(result, "fwVersion"),
        home_id: json_string(result, "homeId"),
        room_id: json_string(result, "roomId"),
    }
}

fn json_i32(value: &Value, key: &str) -> Option<i32> {
    let item = value.get(key)?;
    item.as_i64()
        .map(|number| number as i32)
        .or_else(|| item.as_f64().map(|number| number as i32))
}

fn json_bool(value: &Value, key: &str) -> Option<bool> {
    let item = value.get(key)?;
    if let Some(flag) = item.as_bool() {
        return Some(flag);
    }
    item.as_i64().map(|number| number != 0)
}

fn json_string(value: &Value, key: &str) -> String {
    let Some(item) = value.get(key) else {
        return String::new();
    };
    if let Some(text) = item.as_str() {
        return text.to_string();
    }
    if let Some(number) = item.as_i64() {
        return number.to_string();
    }
    if let Some(number) = item.as_f64() {
        return number.to_string();
    }
    String::new()
}

fn is_timeout(err: &std::io::Error) -> bool {
    matches!(err.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pilot_and_system_config() {
        let pilot = serde_json::json!({
            "method": "getPilot",
            "result": {"mac": "aabbcc", "rssi": -55, "state": true, "sceneId": 11, "dimming": 40}
        });
        let parsed = parse_pilot(&pilot).unwrap();
        assert_eq!(parsed.mac, "aabbcc");
        assert!(parsed.power);
        assert_eq!(parsed.brightness, 40);
        assert_eq!(parsed.scene_id, 11);
        assert_eq!(parsed.r, 0);
        assert_eq!(parsed.kelvin, 0);

        let color = serde_json::json!({
            "method": "getPilot",
            "result": {"state": true, "r": 12, "g": 80, "b": 200, "temp": 2700, "c": 10, "w": 40, "dimming": 80}
        });
        let colored = parse_pilot(&color).unwrap();
        assert_eq!((colored.r, colored.g, colored.b), (12, 80, 200));
        assert_eq!(colored.kelvin, 2700);
        assert_eq!((colored.cold, colored.warm), (10, 40));

        let system = serde_json::json!({
            "method": "getSystemConfig",
            "result": {"moduleName": "Living", "fwVersion": "1.33.0", "homeId": 100, "roomId": 2}
        });
        let info = parse_system(&system);
        assert_eq!(info.module_name, "Living");
        assert_eq!(info.home_id, "100");
        assert_eq!(info.room_id, "2");
    }
}
