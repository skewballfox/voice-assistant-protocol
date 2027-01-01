//! The parts of CoAP (RFC 7252) that the benchmark needs.

pub const CON: u8 = 0;
pub const NON: u8 = 1;
pub const ACK: u8 = 2;

pub const POST: u8 = 0x02;
pub const CHANGED: u8 = 0x44;

pub const OPT_OSCORE: u16 = 9;
pub const OPT_URI_PATH: u16 = 11;
/// RFC 7967.
pub const OPT_NO_RESPONSE: u16 = 258;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The output buffer is too small.
    Full,
    /// The input is not a valid message.
    Malformed,
}

/// Appends to a fixed buffer.
pub struct Writer<'a> {
    buf: &'a mut [u8],
    len: usize,
    last_option: u16,
}

impl<'a> Writer<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Writer { buf, len: 0, last_option: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn bytes(&mut self, b: &[u8]) -> Result<(), Error> {
        let end = self.len + b.len();
        self.buf.get_mut(self.len..end).ok_or(Error::Full)?.copy_from_slice(b);
        self.len = end;
        Ok(())
    }

    pub fn header(&mut self, typ: u8, code: u8, mid: u16, token: &[u8]) -> Result<(), Error> {
        debug_assert!(token.len() <= 8);
        self.bytes(&[0x40 | typ << 4 | token.len() as u8, code])?;
        self.bytes(&mid.to_be_bytes())?;
        self.bytes(token)
    }

    /// Options must be added in ascending order.
    pub fn option(&mut self, number: u16, value: &[u8]) -> Result<(), Error> {
        let delta = number.checked_sub(self.last_option).ok_or(Error::Malformed)?;
        self.last_option = number;
        let (d, dx, dn) = nibble(delta);
        let (l, lx, ln) = nibble(value.len() as u16);
        self.bytes(&[d << 4 | l])?;
        self.bytes(&dx[..dn])?;
        self.bytes(&lx[..ln])?;
        self.bytes(value)
    }

    pub fn payload(&mut self, p: &[u8]) -> Result<(), Error> {
        if p.is_empty() {
            return Ok(());
        }
        self.bytes(&[0xff])?;
        self.bytes(p)
    }
}

fn nibble(v: u16) -> (u8, [u8; 2], usize) {
    match v {
        0..=12 => (v as u8, [0; 2], 0),
        13..=268 => (13, [(v - 13) as u8, 0], 1),
        _ => (14, (v - 269).to_be_bytes(), 2),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Message<'a> {
    pub typ: u8,
    pub code: u8,
    pub mid: u16,
    pub token: &'a [u8],
    pub body: Body<'a>,
}

/// Options and payload: what follows the token, or the code inside OSCORE.
#[derive(Clone, Copy, Debug)]
pub struct Body<'a> {
    options: &'a [u8],
    pub payload: &'a [u8],
}

impl<'a> Message<'a> {
    pub fn parse(b: &'a [u8]) -> Result<Self, Error> {
        let [first, code, m0, m1, rest @ ..] = b else { return Err(Error::Malformed) };
        let tkl = (first & 0x0f) as usize;
        if first >> 6 != 1 || tkl > 8 || rest.len() < tkl {
            return Err(Error::Malformed);
        }
        let (token, body) = rest.split_at(tkl);
        Ok(Message {
            typ: first >> 4 & 3,
            code: *code,
            mid: u16::from_be_bytes([*m0, *m1]),
            token,
            body: Body::parse(body)?,
        })
    }
}

impl<'a> Body<'a> {
    pub fn parse(b: &'a [u8]) -> Result<Self, Error> {
        let mut at = 0;
        while at < b.len() && b[at] != 0xff {
            at = read_option(b, at)?.2;
        }
        let payload = match b.get(at) {
            Some(_) if at + 1 == b.len() => return Err(Error::Malformed),
            Some(_) => &b[at + 1..],
            None => &[],
        };
        Ok(Body { options: &b[..at], payload })
    }

    pub fn option(&self, number: u16) -> Option<&'a [u8]> {
        let (mut at, mut n) = (0, 0u16);
        while at < self.options.len() {
            let (delta, value, next) = read_option(self.options, at).ok()?;
            n = n.checked_add(delta)?;
            if n == number {
                return Some(value);
            }
            at = next;
        }
        None
    }
}

fn read_option(b: &[u8], at: usize) -> Result<(u16, &[u8], usize), Error> {
    fn ext(b: &[u8], at: &mut usize, n: u8) -> Result<u16, Error> {
        let get = |i: usize| b.get(i).copied().ok_or(Error::Malformed);
        Ok(match n {
            0..=12 => n as u16,
            13 => {
                *at += 1;
                get(*at - 1)? as u16 + 13
            }
            14 => {
                *at += 2;
                u16::from_be_bytes([get(*at - 2)?, get(*at - 1)?]).checked_add(269).ok_or(Error::Malformed)?
            }
            _ => return Err(Error::Malformed),
        })
    }
    let first = b[at];
    let mut at = at + 1;
    let delta = ext(b, &mut at, first >> 4)?;
    let len = ext(b, &mut at, first & 0x0f)? as usize;
    let value = b.get(at..at + len).ok_or(Error::Malformed)?;
    Ok((delta, value, at + len))
}
