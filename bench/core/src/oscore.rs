//! OSCORE (RFC 8613) with AES-CCM-16-64-128 and HKDF SHA-256.
//!
//! For measuring only. The keys and sequence numbers are not stored, so a real
//! device could not restart safely with this code.

use crate::coap::{Error as CoapError, Message, Writer, OPT_OSCORE};
use aes::Aes128;
use ccm::aead::{generic_array::GenericArray, AeadInPlace, KeyInit};
use ccm::consts::{U13, U8};
use hkdf::Hkdf;
use sha2::Sha256;

type Aead = ccm::Ccm<Aes128, U8, U13>;

pub const TAG: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Coap(CoapError),
    /// No OSCORE option, or one this code does not support.
    Option,
    /// Wrong key or changed message.
    Decrypt,
    /// This message was received before, or is too old to tell.
    Replay,
}

impl From<CoapError> for Error {
    fn from(e: CoapError) -> Self {
        Error::Coap(e)
    }
}

/// Identifies a request, so that a response can be bound to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestId {
    piv: u64,
    /// The request was sent by us.
    ours: bool,
}

/// IDs are one byte or empty.
pub struct Context {
    sender: Aead,
    recipient: Aead,
    iv: [u8; 13],
    sender_id: Option<u8>,
    recipient_id: Option<u8>,
    next: u64,
    /// Highest sequence number received plus one, and which of the 64 below it were seen.
    seen_top: u64,
    seen: u64,
}

fn id(b: &Option<u8>) -> &[u8] {
    b.as_ref().map_or(&[], core::slice::from_ref)
}

fn derive(hk: &Hkdf<Sha256>, id: &[u8], kind: &[u8], out: &mut [u8]) {
    // CBOR: [id, null, 10, kind, length]
    let mut info = [0u8; 16];
    let mut w = Writer::new(&mut info);
    let ok = w
        .bytes(&[0x85, 0x40 | id.len() as u8])
        .and_then(|_| w.bytes(id))
        .and_then(|_| w.bytes(&[0xf6, 0x0a, 0x60 | kind.len() as u8]))
        .and_then(|_| w.bytes(kind))
        .and_then(|_| w.bytes(&[out.len() as u8]));
    debug_assert!(ok.is_ok());
    let n = w.len();
    let _ = hk.expand(&info[..n], out);
}

/// The sequence number without leading zeros, but at least one byte.
fn short(piv: u64) -> ([u8; 8], usize) {
    let b = piv.to_be_bytes();
    (b, (piv.leading_zeros() as usize / 8).min(7))
}

impl Context {
    pub fn new(secret: &[u8], salt: &[u8], sender_id: Option<u8>, recipient_id: Option<u8>) -> Self {
        let hk = Hkdf::<Sha256>::new(Some(salt), secret);
        let (mut s, mut r, mut iv) = ([0; 16], [0; 16], [0; 13]);
        derive(&hk, id(&sender_id), b"Key", &mut s);
        derive(&hk, id(&recipient_id), b"Key", &mut r);
        derive(&hk, &[], b"IV", &mut iv);
        Context {
            sender: Aead::new(&s.into()),
            recipient: Aead::new(&r.into()),
            iv,
            sender_id,
            recipient_id,
            next: 0,
            seen_top: 0,
            seen: 0,
        }
    }

    fn nonce(&self, id: Option<u8>, piv: u64) -> GenericArray<u8, U13> {
        let mut n = [0u8; 13];
        if let Some(v) = id {
            n[0] = 1;
            n[7] = v;
        }
        n[8..].copy_from_slice(&piv.to_be_bytes()[3..]);
        for (a, b) in n.iter_mut().zip(self.iv) {
            *a ^= b;
        }
        n.into()
    }

    fn aad(kid: Option<u8>, piv: u64, out: &mut [u8; 32]) -> usize {
        let (p, z) = short(piv);
        let kid = id(&kid);
        let inner = 6 + kid.len() + (8 - z);
        let mut w = Writer::new(out);
        // CBOR: ["Encrypt0", h'', bstr([1, [10], kid, piv, h''])]
        let ok = w
            .bytes(b"\x83\x68Encrypt0\x40")
            .and_then(|_| w.bytes(&[0x40 | (inner as u8 + 1), 0x85, 0x01, 0x81, 0x0a, 0x40 | kid.len() as u8]))
            .and_then(|_| w.bytes(kid))
            .and_then(|_| w.bytes(&[0x40 | (8 - z) as u8]))
            .and_then(|_| w.bytes(&p[z..]))
            .and_then(|_| w.bytes(&[0x40]));
        debug_assert!(ok.is_ok());
        w.len()
    }

    /// `inner` writes the protected code, options and payload.
    /// `outer` writes options that stay readable, numbered below 9.
    pub fn request(
        &mut self,
        out: &mut [u8],
        (typ, mid, token): (u8, u16, &[u8]),
        outer: impl FnOnce(&mut Writer) -> Result<(), CoapError>,
        inner: impl FnOnce(&mut Writer) -> Result<(), CoapError>,
    ) -> Result<(usize, RequestId), Error> {
        let piv = self.next;
        self.next += 1;
        let (p, z) = short(piv);
        let mut opt = [0u8; 10];
        let mut o = Writer::new(&mut opt);
        o.bytes(&[0x08 | (8 - z) as u8])?;
        o.bytes(&p[z..])?;
        o.bytes(id(&self.sender_id))?;
        let n = o.len();
        let rid = RequestId { piv, ours: true };
        let len = self.seal(out, (typ, crate::coap::POST, mid, token), &opt[..n], rid, outer, inner)?;
        Ok((len, rid))
    }

    pub fn response(
        &mut self,
        out: &mut [u8],
        (typ, mid, token): (u8, u16, &[u8]),
        rid: RequestId,
        inner: impl FnOnce(&mut Writer) -> Result<(), CoapError>,
    ) -> Result<usize, Error> {
        self.seal(out, (typ, crate::coap::CHANGED, mid, token), &[], rid, |_| Ok(()), inner)
    }

    fn seal(
        &self,
        out: &mut [u8],
        (typ, code, mid, token): (u8, u8, u16, &[u8]),
        option: &[u8],
        rid: RequestId,
        outer: impl FnOnce(&mut Writer) -> Result<(), CoapError>,
        inner: impl FnOnce(&mut Writer) -> Result<(), CoapError>,
    ) -> Result<usize, Error> {
        let mut w = Writer::new(out);
        w.header(typ, code, mid, token)?;
        outer(&mut w)?;
        w.option(OPT_OSCORE, option)?;
        w.bytes(&[0xff])?;
        let start = w.len();
        let mut i = Writer::new(&mut out[start..]);
        inner(&mut i)?;
        let end = start + i.len();
        if end + TAG > out.len() {
            return Err(CoapError::Full.into());
        }
        let kid = if rid.ours { self.sender_id } else { self.recipient_id };
        let mut aad = [0; 32];
        let n = Self::aad(kid, rid.piv, &mut aad);
        let tag = self
            .sender
            .encrypt_in_place_detached(&self.nonce(kid, rid.piv), &aad[..n], &mut out[start..end])
            .map_err(|_| Error::Decrypt)?;
        out[end..end + TAG].copy_from_slice(&tag);
        Ok(end + TAG)
    }

    /// Decrypts a request into `out`: the code, then the options and payload.
    pub fn open_request(&mut self, m: &Message, out: &mut [u8]) -> Result<(usize, RequestId), Error> {
        let opt = m.body.option(OPT_OSCORE).ok_or(Error::Option)?;
        let (&flags, rest) = opt.split_first().ok_or(Error::Option)?;
        let n = (flags & 7) as usize;
        if flags & 0xf8 != 0x08 || !(1..=5).contains(&n) || rest.len() < n || rest[n..] != *id(&self.recipient_id) {
            return Err(Error::Option);
        }
        let piv = rest[..n].iter().fold(0, |a, b| a << 8 | *b as u64);
        let age = self.seen_top.checked_sub(piv + 1);
        if age.is_some_and(|a| a >= 64 || self.seen >> a & 1 == 1) {
            return Err(Error::Replay);
        }
        let rid = RequestId { piv, ours: false };
        let len = self.open(m, rid, out)?;
        // Only an authentic message may move the window.
        match age {
            Some(a) => self.seen |= 1 << a,
            None => {
                let shift = piv + 1 - self.seen_top;
                self.seen = if shift >= 64 { 1 } else { self.seen << shift | 1 };
                self.seen_top = piv + 1;
            }
        }
        Ok((len, rid))
    }

    pub fn open_response(&self, m: &Message, rid: RequestId, out: &mut [u8]) -> Result<usize, Error> {
        match m.body.option(OPT_OSCORE) {
            Some([]) => self.open(m, rid, out),
            _ => Err(Error::Option),
        }
    }

    fn open(&self, m: &Message, rid: RequestId, out: &mut [u8]) -> Result<usize, Error> {
        let len = m.body.payload.len().checked_sub(TAG).ok_or(Error::Decrypt)?;
        let (text, tag) = m.body.payload.split_at(len);
        let out = out.get_mut(..len).ok_or(CoapError::Full)?;
        out.copy_from_slice(text);
        let kid = if rid.ours { self.sender_id } else { self.recipient_id };
        let mut aad = [0; 32];
        let n = Self::aad(kid, rid.piv, &mut aad);
        self.recipient
            .decrypt_in_place_detached(&self.nonce(kid, rid.piv), &aad[..n], out, GenericArray::from_slice(tag))
            .map_err(|_| Error::Decrypt)?;
        Ok(len)
    }

    #[cfg(test)]
    fn set_next(&mut self, n: u64) {
        self.next = n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coap::{ACK, CON, NON, OPT_URI_PATH, POST};

    const SECRET: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
    const SALT: [u8; 8] = [0x9e, 0x7c, 0xa9, 0x22, 0x23, 0x78, 0x63, 0x40];

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    fn pair() -> (Context, Context) {
        (Context::new(&SECRET, &SALT, None, Some(1)), Context::new(&SECRET, &SALT, Some(1), None))
    }

    /// RFC 8613 appendix C.4 (request) and C.7 (response).
    #[test]
    fn rfc_vectors() {
        let (mut client, mut server) = pair();
        client.set_next(20);
        let token = hex("00003974");
        let mut b = [0; 128];
        let (n, rid) = client
            .request(&mut b, (CON, 0x5d1f, &token), |w| w.option(3, b"localhost"), |w| {
                w.bytes(&[1])?;
                w.option(OPT_URI_PATH, b"tv1")
            })
            .unwrap();
        assert_eq!(b[..n], hex("44025d1f00003974396c6f63616c686f7374620914ff612f1092f1776f1c1668b3825e"));

        let mut p = [0; 128];
        let (len, srid) = server.open_request(&Message::parse(&b[..n]).unwrap(), &mut p).unwrap();
        assert_eq!(p[..len], hex("01b3747631"));

        let mut r = [0; 128];
        let rn = server
            .response(&mut r, (ACK, 0x5d1f, &token), srid, |w| {
                w.bytes(&[0x45])?;
                w.payload(b"Hello World!")
            })
            .unwrap();
        assert_eq!(r[..rn], hex("64445d1f0000397490ffdbaad1e9a7e7b2a813d3c31524378303cdafae119106"));
        let len = client.open_response(&Message::parse(&r[..rn]).unwrap(), rid, &mut p).unwrap();
        assert_eq!(&p[2..len], b"Hello World!");
    }

    #[test]
    fn rejects_replay_and_changes() {
        let (mut c, mut s) = pair();
        let mut p = [0; 128];
        let sent: Vec<Vec<u8>> = (0..70)
            .map(|i| {
                let mut b = [0; 128];
                let (n, _) = c.request(&mut b, (NON, i, &[]), |_| Ok(()), |w| w.bytes(&[POST, 0xff, 7])).unwrap();
                b[..n].to_vec()
            })
            .collect();
        let mut open = |b: &[u8]| s.open_request(&Message::parse(b).unwrap(), &mut p).map(|_| ());
        let mut bad = sent[5].clone();
        *bad.last_mut().unwrap() ^= 1;
        assert_eq!(open(&bad), Err(Error::Decrypt));
        assert_eq!(open(&sent[5]), Ok(()));
        assert_eq!(open(&sent[5]), Err(Error::Replay));
        assert_eq!(open(&sent[3]), Ok(()));
        assert_eq!(open(&sent[3]), Err(Error::Replay));
        assert_eq!(open(&sent[69]), Ok(()));
        assert_eq!(open(&sent[4]), Err(Error::Replay)); // too old to tell
        assert_eq!(open(&sent[6]), Ok(()));
    }

    #[test]
    fn malformed_input_does_not_panic() {
        let (mut c, mut s) = pair();
        let mut b = [0; 128];
        let (n, _) = c.request(&mut b, (NON, 1, &[1, 2]), |_| Ok(()), |w| w.bytes(&[POST, 0xff, 7])).unwrap();
        for cut in 0..n {
            for flip in 0..=255u8 {
                let mut m = b[..n].to_vec();
                m[cut] ^= flip;
                for m in [&m[..], &m[..cut]] {
                    if let Ok(m) = Message::parse(m) {
                        let _ = s.open_request(&m, &mut [0; 128]);
                    }
                }
            }
        }
    }
}
