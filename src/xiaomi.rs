//! Xiaomi and Redmi earbuds: the levels of the left and right bud and of the case, over the vendor RFCOMM service
//! `SPP_XM` (UUID 0000FD2D-...), the one the Xiaomi Earbuds app uses. Windows itself holds only one level for them.
//! The protocol and the challenge-response (a SAFER+ variant) follow Gadgetbridge's `redmibuds` support (AGPL,
//! reimplemented from its description). Reads only: authentication and GET_DEVICE_INFO, no setting is sent.

const HEADER: [u8; 3] = [0xFE, 0xDC, 0xBA];
const TRAILER: u8 = 0xEF;

const PHONE_REQUEST: u8 = 0xC4;
const RESPONSE: u8 = 0x04;

const GET_DEVICE_INFO: u8 = 0x02;
const REPORT_STATUS: u8 = 0x0E;
const AUTH_CHALLENGE: u8 = 0x50;
const AUTH_CONFIRM: u8 = 0x51;

/// One level: percent and whether it charges.
pub type Level = (u8, bool);

/// Left bud, right bud, case; none where the buds don't know (0xFF: a bud in the closed case, the case away).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Levels {
    pub left: Option<Level>,
    pub right: Option<Level>,
    pub case: Option<Level>,
}

fn is_request(ty: u8) -> bool {
    ty & 0x40 != 0
}

fn encode(ty: u8, opcode: u8, seq: u8, payload: &[u8]) -> Vec<u8> {
    let extra = if is_request(ty) { 1 } else { 2 };
    let mut m = HEADER.to_vec();
    m.extend([ty, opcode]);
    m.extend(((payload.len() + extra) as u16).to_be_bytes());
    if !is_request(ty) {
        m.push(0);
    }
    m.push(seq);
    m.extend(payload);
    m.push(TRAILER);
    m
}

#[derive(Debug, PartialEq)]
struct Message {
    ty: u8,
    opcode: u8,
    seq: u8,
    payload: Vec<u8>,
}

/// Takes the first whole message off `buf` (garbage before a header is dropped); none until one has fully arrived.
fn take(buf: &mut Vec<u8>) -> Option<Message> {
    let start = buf.windows(3).position(|w| w == HEADER)?;
    buf.drain(..start);
    if buf.len() < 7 {
        return None;
    }
    let len = u16::from_be_bytes([buf[5], buf[6]]) as usize;
    let total = len + 8;
    let head = if is_request(buf[3]) { 1 } else { 2 };
    if len < head {
        buf.drain(..3);
        return None;
    }
    if buf.len() < total {
        return None;
    }
    let m: Vec<u8> = buf.drain(..total).collect();
    Some(Message { ty: m[3], opcode: m[4], seq: m[6 + head], payload: m[7 + head..total - 1].to_vec() })
}

fn level(b: u8) -> Option<Level> {
    (b != 0xFF).then(|| ((b & 0x7F).min(100), b & 0x80 != 0))
}

/// The TLVs (`len, index, data...`) of a device info or status payload: the battery one is index `key`.
fn levels_in(payload: &[u8], key: u8) -> Option<Levels> {
    let mut i = 0;
    while i + 1 < payload.len() {
        let len = payload[i] as usize;
        if payload[i + 1] == key {
            let d = payload.get(i + 2..i + 5)?;
            return Some(Levels { left: level(d[0]), right: level(d[1]), case: level(d[2]) });
        }
        i += len + 1;
    }
    None
}

// ---------------------------------------------------------------- authentication

mod auth {
    const PATTERN: u16 = 0x9999;
    const SEQ: [u8; 16] = [0x11, 0x22, 0x33, 0x33, 0x22, 0x11, 0x11, 0x22, 0x33, 0x33, 0x22, 0x11, 0x11, 0x22, 0x33, 0x33];
    const COEF: [[u8; 16]; 16] = [
        [2, 1, 1, 1, 4, 2, 1, 1, 2, 2, 4, 2, 4, 4, 16, 8],
        [2, 1, 1, 1, 4, 2, 1, 1, 1, 1, 2, 1, 2, 2, 8, 4],
        [1, 1, 4, 2, 2, 2, 4, 2, 16, 8, 4, 4, 2, 1, 1, 1],
        [1, 1, 4, 2, 1, 1, 2, 1, 8, 4, 2, 2, 2, 1, 1, 1],
        [16, 8, 2, 2, 4, 2, 4, 4, 1, 1, 4, 2, 1, 1, 2, 1],
        [8, 4, 1, 1, 2, 1, 2, 2, 1, 1, 4, 2, 1, 1, 2, 1],
        [2, 2, 4, 2, 4, 4, 16, 8, 2, 1, 1, 1, 4, 2, 1, 1],
        [1, 1, 2, 1, 2, 2, 8, 4, 2, 1, 1, 1, 4, 2, 1, 1],
        [4, 2, 4, 4, 16, 8, 2, 2, 1, 1, 2, 1, 1, 1, 4, 2],
        [2, 1, 2, 2, 8, 4, 1, 1, 1, 1, 2, 1, 1, 1, 4, 2],
        [4, 4, 16, 8, 1, 1, 2, 1, 4, 2, 1, 1, 4, 2, 2, 2],
        [2, 2, 8, 4, 1, 1, 2, 1, 4, 2, 1, 1, 2, 1, 1, 1],
        [1, 1, 2, 1, 1, 1, 4, 2, 4, 4, 16, 8, 2, 2, 4, 2],
        [1, 1, 2, 1, 1, 1, 4, 2, 2, 2, 8, 4, 1, 1, 2, 1],
        [4, 2, 1, 1, 2, 1, 1, 1, 4, 2, 2, 2, 16, 8, 4, 4],
        [4, 2, 1, 1, 2, 1, 1, 1, 2, 1, 1, 1, 8, 4, 2, 2],
    ];

    fn pow45(e: u32) -> u32 {
        (0..e).fold(1u32, |a, _| a * 45 % 257)
    }

    fn xor_lane(i: usize) -> bool {
        PATTERN & (1 << i) != 0
    }

    /// The answer to the buds' 16-byte challenge.
    pub fn respond(challenge: &[u8; 16]) -> [u8; 16] {
        let exp: Vec<u8> = (0..256).map(|i| pow45(i) as u8).collect(); // 45^128 = 256 -> 0
        let mut log = [0u8; 256];
        log[0] = 128;
        for i in 1..256u32 {
            let m = pow45(i);
            if m != 256 {
                log[m as usize] = i as u8;
            }
        }
        // Key schedule.
        let mut k0 = *challenge;
        k0[15] ^= 6;
        let mut reg: Vec<u8> = k0.to_vec();
        reg.push(k0.iter().fold(0, |a, b| a ^ b));
        let mut keys = vec![k0];
        for k in 1..17usize {
            for r in reg.iter_mut() {
                *r = r.rotate_left(3);
            }
            let mut key = [0u8; 16];
            for (i, b) in key.iter_mut().enumerate() {
                let bias = pow45(pow45((17 * (k + 1) + i + 1) as u32)) as u8;
                *b = reg[(k + i) % 17].wrapping_add(bias);
            }
            keys.push(key);
        }
        // Eight rounds over SEQ.
        let mut c = SEQ;
        for round in 0..8 {
            for i in 0..16 {
                if round == 2 {
                    c[i] = if xor_lane(i) { c[i] ^ SEQ[i] } else { c[i].wrapping_add(SEQ[i]) };
                }
            }
            for i in 0..16 {
                let k = keys[round * 2][i];
                c[i] = if xor_lane(i) { exp[(c[i] ^ k) as usize] } else { log[c[i].wrapping_add(k) as usize] };
                let k = keys[round * 2 + 1][i];
                c[i] = if xor_lane(i) { c[i].wrapping_add(k) } else { c[i] ^ k };
            }
            let copy = c;
            for i in 0..16 {
                c[i] = (0..16).fold(0u8, |a, j| a.wrapping_add(COEF[i][j].wrapping_mul(copy[j])));
            }
        }
        for i in 0..16 {
            c[i] = if xor_lane(i) { c[i] ^ keys[16][i] } else { c[i].wrapping_add(keys[16][i]) };
        }
        c
    }
}

// ---------------------------------------------------------------- the session

/// What to send for one message from the buds; `Some(levels)` once they are known.
fn answer(m: &Message, seq: &mut u8, out: &mut Vec<Vec<u8>>) -> Option<Levels> {
    let mut next = || {
        *seq = seq.wrapping_add(1);
        seq.wrapping_sub(1)
    };
    match (m.opcode, is_request(m.ty)) {
        // They answered our challenge (not checked, as in Gadgetbridge): confirm.
        (AUTH_CHALLENGE, false) => out.push(encode(PHONE_REQUEST, AUTH_CONFIRM, next(), &[1, 0])),
        (AUTH_CHALLENGE, true) => {
            let challenge: [u8; 16] = m.payload.get(1..17)?.try_into().ok()?;
            let mut p = vec![1];
            p.extend(auth::respond(&challenge));
            out.push(encode(RESPONSE, AUTH_CHALLENGE, m.seq, &p));
        }
        (AUTH_CONFIRM, true) => {
            out.push(encode(RESPONSE, AUTH_CONFIRM, m.seq, &[1]));
            out.push(encode(PHONE_REQUEST, GET_DEVICE_INFO, next(), &[0xFF; 4]));
        }
        (GET_DEVICE_INFO, false) => return levels_in(&m.payload, 0x07),
        (REPORT_STATUS, true) => {
            out.push(encode(RESPONSE, REPORT_STATUS, m.seq, &[]));
            return levels_in(&m.payload, 0x00);
        }
        _ => {}
    }
    None
}

/// Connects to the buds at `address` (12 hex digits), authenticates and reads the levels; at most a few seconds.
pub fn read(address: &str) -> Result<Levels, String> {
    let addr = u64::from_str_radix(address, 16).map_err(|_| format!("bad address {address}"))?;
    let sock = win::Rfcomm::connect(addr)?;
    let mut seq = 0u8;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let mut p = vec![1];
    p.extend(nonce.to_le_bytes());
    sock.send(&encode(PHONE_REQUEST, AUTH_CHALLENGE, seq, &p))?;
    seq += 1;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut buf = Vec::new();
    while std::time::Instant::now() < deadline {
        buf.extend(sock.recv()?);
        while let Some(m) = take(&mut buf) {
            let mut out = Vec::new();
            let found = answer(&m, &mut seq, &mut out);
            for o in out {
                sock.send(&o)?;
            }
            if let Some(l) = found {
                return Ok(l);
            }
        }
    }
    Err("no battery answer".into())
}

mod win {
    use windows_sys::core::GUID;
    use windows_sys::Win32::Devices::Bluetooth::{AF_BTH, BTHPROTO_RFCOMM, SOCKADDR_BTH};
    use windows_sys::Win32::Networking::WinSock::*;

    const SPP_XM: GUID = GUID::from_u128(0x0000FD2D_0000_1000_8000_00805F9B34FB);

    pub struct Rfcomm(SOCKET);

    impl Rfcomm {
        pub fn connect(addr: u64) -> Result<Rfcomm, String> {
            unsafe {
                let mut wsa: WSADATA = std::mem::zeroed();
                if WSAStartup(0x0202, &mut wsa) != 0 {
                    return Err("WSAStartup failed".into());
                }
                let s = socket(AF_BTH as i32, SOCK_STREAM, BTHPROTO_RFCOMM as i32);
                if s == INVALID_SOCKET {
                    WSACleanup();
                    return Err(format!("socket failed ({})", WSAGetLastError()));
                }
                let me = Rfcomm(s);
                let timeout: u32 = 1000;
                for opt in [SO_RCVTIMEO, SO_SNDTIMEO] {
                    setsockopt(s, SOL_SOCKET, opt, &timeout as *const u32 as *const u8, 4);
                }
                // Port 0 with a service id: Windows finds the channel over SDP.
                let sa = SOCKADDR_BTH { addressFamily: AF_BTH, btAddr: addr, serviceClassId: SPP_XM, port: 0 };
                if connect(s, &sa as *const _ as *const SOCKADDR, std::mem::size_of::<SOCKADDR_BTH>() as i32) != 0 {
                    return Err(format!("connect failed ({})", WSAGetLastError()));
                }
                Ok(me)
            }
        }

        pub fn send(&self, data: &[u8]) -> Result<(), String> {
            let n = unsafe { send(self.0, data.as_ptr(), data.len() as i32, 0) };
            if n != data.len() as i32 {
                return Err(format!("send failed ({})", unsafe { WSAGetLastError() }));
            }
            Ok(())
        }

        /// What arrived within the timeout (possibly nothing).
        pub fn recv(&self) -> Result<Vec<u8>, String> {
            let mut buf = [0u8; 1024];
            let n = unsafe { recv(self.0, buf.as_mut_ptr(), buf.len() as i32, 0) };
            match n {
                0 => Err("closed by the buds".into()),
                n if n > 0 => Ok(buf[..n as usize].to_vec()),
                _ if unsafe { WSAGetLastError() } == WSAETIMEDOUT => Ok(Vec::new()),
                _ => Err(format!("recv failed ({})", unsafe { WSAGetLastError() })),
            }
        }
    }

    impl Drop for Rfcomm {
        fn drop(&mut self) {
            unsafe {
                closesocket(self.0);
                WSACleanup();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip_through_the_stream() {
        let mut buf = vec![0x00, 0x11];
        buf.extend(encode(RESPONSE, GET_DEVICE_INFO, 7, &[4, 7, 0x55, 0xE0, 0xFF]));
        buf.extend(encode(0xC7, REPORT_STATUS, 9, &[]));
        let half = buf.split_off(10);
        assert_eq!(take(&mut buf), None);
        buf.extend(half);
        assert_eq!(take(&mut buf), Some(Message { ty: RESPONSE, opcode: GET_DEVICE_INFO, seq: 7, payload: vec![4, 7, 0x55, 0xE0, 0xFF] }));
        assert_eq!(take(&mut buf), Some(Message { ty: 0xC7, opcode: REPORT_STATUS, seq: 9, payload: vec![] }));
        assert!(buf.is_empty());
    }

    #[test]
    fn request_header_matches_gadgetbridge() {
        // FE DC BA, type, opcode, length = payload + 1, seq, payload, EF.
        assert_eq!(encode(PHONE_REQUEST, GET_DEVICE_INFO, 3, &[0xFF; 4]), [0xFE, 0xDC, 0xBA, 0xC4, 0x02, 0, 5, 3, 0xFF, 0xFF, 0xFF, 0xFF, 0xEF]);
        assert_eq!(encode(RESPONSE, AUTH_CONFIRM, 2, &[1]), [0xFE, 0xDC, 0xBA, 0x04, 0x51, 0, 3, 0, 2, 1, 0xEF]);
    }

    #[test]
    fn battery_tlv_left_right_case() {
        let info = [4, 1, 1, 2, 3, 4, 7, 0x55, 0xE0, 0xFF];
        assert_eq!(levels_in(&info, 7), Some(Levels { left: Some((85, false)), right: Some((96, true)), case: None }));
        assert_eq!(levels_in(&[3, 1, 0, 0], 7), None);
        assert_eq!(levels_in(&[9, 7, 1], 7), None);
    }

    #[test]
    fn challenge_response_is_deterministic_and_keyed() {
        let a = auth::respond(&[0; 16]);
        assert_eq!(a, auth::respond(&[0; 16]));
        assert_ne!(a, auth::respond(&[1; 16]));
    }
}
