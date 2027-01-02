//! Phase 2: the same messages in four formats. Protobuf is measured with two libraries.

use anyhow::{ensure, Context, Result};
use base64::{prelude::BASE64_STANDARD, Engine};
use micropb::{MessageDecode, MessageEncode, PbEncoder};
use perf_event::{events::Hardware, Builder, Counter, Group};
use prost::Message;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::hint::black_box;
use vap_bench_messages as micro;

/// Bytes as base64 in JSON, and as they are in CBOR.
fn bytes<S: Serializer>(b: &[u8], s: S) -> Result<S::Ok, S::Error> {
    if s.is_human_readable() {
        s.serialize_str(&BASE64_STANDARD.encode(b))
    } else {
        s.serialize_bytes(b)
    }
}

fn from_bytes<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
    struct V;
    impl serde::de::Visitor<'_> for V {
        type Value = Vec<u8>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("bytes")
        }
        fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Vec<u8>, E> {
            BASE64_STANDARD.decode(v).map_err(E::custom)
        }
        fn visit_bytes<E>(self, v: &[u8]) -> Result<Vec<u8>, E> {
            Ok(v.to_vec())
        }
    }
    if d.is_human_readable() {
        d.deserialize_str(V)
    } else {
        d.deserialize_bytes(V)
    }
}

macro_rules! message {
    ($(#[$m:meta])* $name:ident { $($(#[$f:meta])* $field:ident: $t:ty,)* }) => {
        $(#[$m])*
        #[derive(Clone, PartialEq, prost::Message, Serialize, Deserialize, minicbor::Encode, minicbor::Decode)]
        #[serde(rename_all = "camelCase")]
        #[cbor(map)]
        pub struct $name { $($(#[$f])* pub $field: $t,)* }
    };
}

message!(Wake {
    #[prost(string, tag = "1")] #[n(1)] word: String,
    #[prost(uint32, tag = "2")] #[n(2)] age_ms: u32,
    #[prost(sint32, tag = "3")] #[n(3)] speech_db: i32,
    #[prost(sint32, tag = "4")] #[n(4)] noise_db: i32,
});
message!(ListenStart {
    #[prost(uint32, tag = "1")] #[n(1)] stream_id: u32,
    #[prost(uint32, tag = "2")] #[n(2)] codec: u32,
    #[prost(uint32, tag = "3")] #[n(3)] sample_rate: u32,
    #[prost(message, optional, tag = "4")] #[n(4)] wake: Option<Wake>,
    #[prost(bool, tag = "5")] #[n(5)] can_support: bool,
    #[prost(uint32, repeated, tag = "6")] #[n(6)] processing: Vec<u32>,
});
message!(AudioChunk {
    #[prost(uint32, tag = "1")] #[n(1)] stream_id: u32,
    #[prost(uint32, tag = "2")] #[n(2)] seq: u32,
    #[prost(uint64, tag = "3")] #[n(3)] sample_index: u64,
    #[prost(bytes = "vec", tag = "4")] #[n(4)]
    #[cbor(with = "minicbor::bytes")]
    #[serde(serialize_with = "bytes", deserialize_with = "from_bytes")]
    audio: Vec<u8>,
});
message!(StreamState {
    #[prost(uint32, tag = "1")] #[n(1)] stream_id: u32,
    #[prost(uint32, tag = "2")] #[n(2)] role: u32,
    #[prost(string, tag = "3")] #[n(3)] session_id: String,
    #[prost(uint32, tag = "4")] #[n(4)] reason: u32,
});
message!(Slot {
    #[prost(string, tag = "1")] #[n(1)] name: String,
    #[prost(string, tag = "2")] #[n(2)] value: String,
});
message!(SkillRequest {
    #[prost(string, tag = "1")] #[n(1)] session_id: String,
    #[prost(string, tag = "2")] #[n(2)] intent: String,
    #[prost(message, repeated, tag = "3")] #[n(3)] slots: Vec<Slot>,
    #[prost(string, tag = "4")] #[n(4)] language: String,
    #[prost(string, tag = "5")] #[n(5)] text: String,
});

pub struct Row {
    pub message: &'static str,
    pub format: &'static str,
    pub size: usize,
    pub encode: Cost,
    pub decode: Cost,
}

/// What one operation costs the processor, not counting the kernel or other programs.
#[derive(Clone, Copy)]
pub struct Cost {
    /// Almost the same on every run.
    pub instructions: f64,
    /// Clock ticks. Depends on this processor, but not on its current speed.
    pub cycles: f64,
}

struct Counters {
    group: Group,
    instructions: Counter,
    cycles: Counter,
}

impl Counters {
    fn new() -> Result<Self> {
        let help = "cannot read the processor's counters: check that /proc/sys/kernel/perf_event_paranoid is 2 or less";
        let mut group = Group::new().context(help)?;
        // Counts this thread only, and leaves out the kernel.
        let instructions = group.add(&Builder::new(Hardware::INSTRUCTIONS)).context(help)?;
        let cycles = group.add(&Builder::new(Hardware::CPU_CYCLES)).context(help)?;
        Ok(Counters { group, instructions, cycles })
    }

    /// The median of several rounds.
    fn cost(&mut self, mut f: impl FnMut()) -> Result<Cost> {
        const TIMES: u32 = 2000;
        (0..TIMES).for_each(|_| f());
        let (mut i, mut c) = (vec![], vec![]);
        for _ in 0..51 {
            self.group.reset()?;
            self.group.enable()?;
            (0..TIMES).for_each(|_| f());
            self.group.disable()?;
            let r = self.group.read()?;
            i.push(r[&self.instructions] as f64 / TIMES as f64);
            c.push(r[&self.cycles] as f64 / TIMES as f64);
        }
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        let cost = Cost { instructions: median(&mut i), cycles: median(&mut c) };
        ensure!(cost.instructions > 0.0 && cost.cycles > 0.0, "the processor's counters did not count");
        Ok(cost)
    }
}

fn row<T: PartialEq>(
    message: &'static str,
    format: &'static str,
    m: &T,
    enc: &dyn Fn(&mut Vec<u8>),
    dec: &dyn Fn(&[u8]) -> T,
    (out, counters): (&mut Vec<Row>, &mut Counters),
) -> Result<()> {
    let mut b = Vec::with_capacity(4096);
    enc(&mut b);
    assert!(dec(&b) == *m, "{format} changed {message}");
    let size = b.len();
    let data = b.clone();
    let encode = counters.cost(|| {
        b.clear();
        enc(&mut b);
        black_box(&b);
    })?;
    let decode = counters.cost(|| {
        black_box(dec(black_box(&data)));
    })?;
    out.push(Row { message, format, size, encode, decode });
    Ok(())
}

/// `M` is the same message, generated by micropb.
fn rows<T, M>(message: &'static str, m: &T, out: &mut Vec<Row>, counters: &mut Counters) -> Result<()>
where
    T: Message + Default + PartialEq + Serialize + for<'a> Deserialize<'a> + minicbor::Encode<()> + for<'a> minicbor::Decode<'a, ()>,
    M: MessageEncode + MessageDecode + Default + PartialEq,
{
    // micropb must read what prost wrote, and the other way round.
    let micro = |b: &[u8]| {
        let mut v = M::default();
        assert!(v.decode_from_bytes(b).is_ok(), "micropb cannot read {message}");
        v
    };
    let small = micro(&m.encode_to_vec());
    let write = |b: &mut Vec<u8>| small.encode(&mut PbEncoder::new(b)).unwrap();
    let mut b = vec![];
    write(&mut b);
    assert!(<T as Message>::decode(&b[..]).unwrap() == *m, "prost cannot read {message} from micropb");

    row(message, "protobuf (micropb)", &small, &write, &micro, (out, counters))?;
    let mut row = |format, enc: &dyn Fn(&mut Vec<u8>), dec: &dyn Fn(&[u8]) -> T| row(message, format, m, enc, dec, (out, counters));
    row("protobuf (prost)", &|b| Message::encode(m, b).unwrap(), &|b| <T as Message>::decode(b).unwrap())?;
    row("CBOR, numbered fields", &|b| minicbor::encode(m, b).unwrap(), &|b| minicbor::decode(b).unwrap())?;
    row("CBOR, named fields", &|b| ciborium::into_writer(m, b).unwrap(), &|b| ciborium::from_reader(b).unwrap())?;
    row("JSON", &|b| serde_json::to_writer(b, m).unwrap(), &|b| serde_json::from_slice(b).unwrap())
}

pub fn measure() -> Result<Vec<Row>> {
    let counters = &mut Counters::new()?;
    let session = "0192f1c4-5b7e-7c3a-9d10-2f6b8a4e1c55".to_string();
    let audio = |n: usize| AudioChunk {
        stream_id: 7,
        seq: 412,
        sample_index: 210_944,
        audio: (0..n).map(|i| (i * 167 + 13) as u8).collect(),
    };
    let mut o = vec![];
    let wake = Wake { word: "hey_assistant".into(), age_ms: 180, speech_db: -32, noise_db: -61 };
    rows::<_, micro::ListenStart>(
        "ListenStart",
        &ListenStart { stream_id: 7, codec: 1, sample_rate: 16000, wake: Some(wake), can_support: true, processing: vec![1, 2] },
        &mut o,
        counters,
    )?;
    rows::<_, micro::AudioChunk>("AudioChunk, 1,024 bytes", &audio(1024), &mut o, counters)?;
    rows::<_, micro::AudioChunk>("AudioChunk, 60 bytes", &audio(60), &mut o, counters)?;
    rows::<_, micro::StreamState>("StreamState", &StreamState { stream_id: 7, role: 1, session_id: session.clone(), reason: 2 }, &mut o, counters)?;
    let slot = |n: &str, v: &str| Slot { name: n.into(), value: v.into() };
    rows::<_, micro::SkillRequest>(
        "Skill request",
        &SkillRequest {
            session_id: session,
            intent: "lights.set".into(),
            slots: vec![slot("room", "kitchen"), slot("brightness", "40")],
            language: "en-US".into(),
            text: "set the kitchen lights to forty percent".into(),
        },
        &mut o,
        counters,
    )?;
    Ok(o)
}

pub fn render(rows: &[Row]) -> String {
    let mut o = String::from("| Message | Format | Bytes | Encode: instructions | cycles | Decode: instructions | cycles |\n|---|---|---|---|---|---|---|\n");
    for r in rows {
        o += &format!("| {} | {} | {} | {:.0} | {:.0} | {:.0} | {:.0} |\n",
            r.message, r.format, r.size, r.encode.instructions, r.encode.cycles, r.decode.instructions, r.decode.cycles
        );
    }
    o += "\nMemory for one decoded message with micropb, which reserves the largest size of every field:\n\n";
    for (name, size) in [
        ("ListenStart", size_of::<micro::ListenStart>()),
        ("AudioChunk", size_of::<micro::AudioChunk>()),
        ("StreamState", size_of::<micro::StreamState>()),
        ("Skill request", size_of::<micro::SkillRequest>()),
    ] {
        o += &format!("- {name}: {size} bytes\n");
    }
    o
}
