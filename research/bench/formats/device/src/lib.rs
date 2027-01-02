//! A satellite's messages in each format. No standard library, and no heap.
#![cfg_attr(not(test), no_std)]

/// What a transport needs to know about a call. `../methods.rs` generates these from the contract.
#[cfg(feature = "protobuf")]
pub trait Method {
    type In: micropb::MessageEncode + micropb::MessageDecode + Default;
    type Out: micropb::MessageEncode + micropb::MessageDecode + Default;
    const PATH: &'static str;
    const CLIENT_STREAMING: bool;
    const SERVER_STREAMING: bool;
}

/// Generated from the contract.
#[cfg(feature = "protobuf")]
pub mod protobuf {
    #[allow(clippy::all, nonstandard_style, unused, irrefutable_let_patterns)]
    mod generated {
        include!(concat!(env!("OUT_DIR"), "/vap.rs"));
    }
    pub use generated::vap_::v1alpha1_::*;
    use micropb::{MessageDecode, MessageEncode, PbEncoder};

    pub fn read<T: MessageDecode + Default>(b: &[u8]) -> Option<T> {
        let mut v = T::default();
        v.decode_from_bytes(b).ok()?;
        Some(v)
    }

    pub fn write(m: &impl MessageEncode, out: &mut heapless::Vec<u8, 1500>) -> bool {
        m.encode(&mut PbEncoder::new(out)).is_ok()
    }
}

#[cfg(all(test, feature = "protobuf"))]
#[allow(clippy::all, nonstandard_style, unused, irrefutable_let_patterns)]
mod unrelated {
    include!(concat!(env!("OUT_DIR"), "/library.rs"));
}

/// Written by hand, because no generator makes such types from AsyncAPI. The limits are the same as in the contract.
#[cfg(any(feature = "json", feature = "cbor"))]
pub mod named {
    use base64::{prelude::BASE64_STANDARD, Engine};
    use heapless::{String, Vec};
    use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Bytes(pub Vec<u8, 1024>);

    impl Serialize for Bytes {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            if !s.is_human_readable() {
                return s.serialize_bytes(&self.0);
            }
            let mut b = [0; 1368];
            let n = BASE64_STANDARD.encode_slice(&self.0, &mut b).map_err(|_| serde::ser::Error::custom("size"))?;
            s.serialize_str(core::str::from_utf8(&b[..n]).unwrap_or_default())
        }
    }

    impl<'de> Deserialize<'de> for Bytes {
        fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
            struct V;
            impl de::Visitor<'_> for V {
                type Value = Bytes;
                fn expecting(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
                    f.write_str("bytes")
                }
                fn visit_bytes<E: de::Error>(self, v: &[u8]) -> Result<Bytes, E> {
                    Vec::from_slice(v).map(Bytes).map_err(|_| E::custom("too long"))
                }
                fn visit_str<E: de::Error>(self, v: &str) -> Result<Bytes, E> {
                    let mut b = [0; 1026];
                    let n = BASE64_STANDARD.decode_slice(v, &mut b).map_err(|_| E::custom("base64"))?;
                    self.visit_bytes(&b[..n])
                }
            }
            if d.is_human_readable() { d.deserialize_str(V) } else { d.deserialize_bytes(V) }
        }
    }

    fn no(b: &bool) -> bool {
        !b
    }

    macro_rules! types {
        ($($(#[$m:meta])* $kind:ident $name:ident { $($body:tt)* })*) => {
            $(#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] $(#[$m])* pub $kind $name { $($body)* })*
        };
    }

    types! {
        #[serde(rename_all = "camelCase")]
        struct Turn { pub conversation: String<36>, pub number: u32 }
        #[serde(rename_all = "snake_case")]
        enum Codec { PcmS16le, Opus }
        #[serde(rename_all = "camelCase")]
        struct AudioFormat { pub codec: Codec, pub sample_rate: u32 }
        struct Audio { pub data: Bytes }
        #[serde(rename_all = "snake_case")]
        enum StartedBy { WakeWord, Button, Coordinator }
        #[serde(rename_all = "camelCase")]
        struct ListenStart {
            pub started_by: StartedBy,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub wake_word: Option<String<32>>,
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub wake_word_end_ms: Option<u32>,
            pub format: AudioFormat,
        }
        #[serde(rename_all = "camelCase")]
        enum ListenUp { Start(ListenStart), Audio(Audio) }
        #[serde(rename_all = "snake_case")]
        enum Part { Primary, Supporting, Released }
        struct Assigned { pub part: Part, #[serde(default, skip_serializing_if = "Option::is_none")] pub turn: Option<Turn> }
        #[serde(rename_all = "camelCase")]
        struct Transcript {
            #[serde(default)] pub text: String<512>,
            #[serde(default, skip_serializing_if = "no", rename = "final")] pub is_final: bool,
            #[serde(default, skip_serializing_if = "no")] pub speech_ended: bool,
        }
        struct Empty {}
        #[serde(rename_all = "camelCase")]
        enum ListenDown { Assigned(Assigned), Transcript(Transcript), Stop(Empty) }
        struct SpeakStart { pub turn: Turn, pub format: AudioFormat }
        #[serde(rename_all = "camelCase")]
        enum SpeakDown { Start(SpeakStart), Audio(Audio), Stop(Empty) }
        #[serde(rename_all = "snake_case")]
        enum PlaybackEnd { Complete, WakeWord, Button, Stopped }
        #[serde(rename_all = "camelCase")]
        struct SpeakUp { #[serde(default)] pub played_ms: u32, #[serde(default, skip_serializing_if = "Option::is_none")] pub end: Option<PlaybackEnd> }
        #[serde(rename_all = "snake_case")]
        enum State { Listening, Thinking, Speaking, Done, Failed }
        struct ShowStateRequest { pub state: State }
    }

    #[cfg(feature = "json")]
    pub mod json {
        pub fn read<T: serde::de::DeserializeOwned>(b: &[u8]) -> Option<T> {
            serde_json_core::from_slice(b).ok().map(|x| x.0)
        }
        pub fn write(m: &impl serde::Serialize, out: &mut heapless::Vec<u8, 1500>) -> bool {
            out.resize_default(1500).is_ok() && serde_json_core::to_slice(m, out).map(|n| out.truncate(n)).is_ok()
        }
    }

    #[cfg(feature = "cbor")]
    pub mod cbor {
        use minicbor_serde::{Deserializer, Serializer};
        pub fn read<T: serde::de::DeserializeOwned>(b: &[u8]) -> Option<T> {
            T::deserialize(&mut Deserializer::new(b)).ok()
        }
        pub fn write(m: &impl serde::Serialize, out: &mut heapless::Vec<u8, 1500>) -> bool {
            let mut b = [0u8; 1500];
            let mut w = minicbor::encode::write::Cursor::new(&mut b[..]);
            m.serialize(&mut Serializer::new(&mut w)).is_ok() && { let n = w.position(); out.extend_from_slice(&b[..n]).is_ok() }
        }
    }
}

/// Reads what Python wrote for the example conversations, and writes it again. Run `just sizes` first.
#[cfg(all(test, feature = "protobuf", feature = "json", feature = "cbor"))]
mod tests {
    use base64::{prelude::BASE64_STANDARD, Engine};

    /// Generic code that works for every call: the generated types say which messages belong to it.
    #[test]
    fn a_generic_transport_can_use_the_generated_calls() {
        use crate::{protobuf::*, Method};
        fn answer<M: Method>(request: &[u8], f: impl Fn(M::In) -> M::Out) -> (&'static str, heapless::Vec<u8, 1500>) {
            let mut out = heapless::Vec::new();
            assert!(write(&f(read(request).unwrap()), &mut out));
            (M::PATH, out)
        }
        let mut request = heapless::Vec::new();
        let mut m = ShowStateRequest::default();
        m.state = State::Done;
        assert!(write(&m, &mut request));
        let (path, _) = answer::<SatelliteService_methods::ShowState>(&request, |r: ShowStateRequest| {
            assert!(r.state == State::Done);
            ShowStateResponse::default()
        });
        assert_eq!(path, "/vap.v1alpha1.SatelliteService/ShowState");
        assert!(HandlerService_methods::Handle::CLIENT_STREAMING && !AnnounceService_methods::Announce::SERVER_STREAMING);
    }

    #[test]
    fn the_generator_is_not_only_for_vap() {
        use crate::{unrelated::Library_methods::*, Method};
        assert_eq!([Open::PATH, Discuss::PATH], ["/Library/Open", "/Library/Discuss"]);
        assert_eq!([Read::CLIENT_STREAMING, Read::SERVER_STREAMING], [false, true]);
    }

    #[test]
    fn a_satellite_reads_and_writes_every_example() {
        let file = std::fs::read_to_string("../work/messages.jsonl").expect("run `just sizes` first");
        let mut n = 0;
        for line in file.lines() {
            let x: serde_json::Value = serde_json::from_str(line).unwrap();
            let bytes = |k: &str| BASE64_STANDARD.decode(x[k].as_str().unwrap()).unwrap();
            macro_rules! check {
                ($t:ident) => {{
                    let mut o = heapless::Vec::new();
                    let m: crate::protobuf::$t = crate::protobuf::read(&bytes("Proto")).unwrap();
                    assert!(crate::protobuf::write(&m, &mut o) && o[..] == bytes("Proto"), "protobuf {line}");
                    let json = x["Body"].to_string();
                    let m: crate::named::$t = crate::named::json::read(json.as_bytes()).unwrap_or_else(|| panic!("json {line}"));
                    o.clear();
                    assert!(crate::named::json::write(&m, &mut o));
                    assert_eq!(serde_json::from_slice::<serde_json::Value>(&o).unwrap(), x["Body"]);
                    let c: crate::named::$t = crate::named::cbor::read(&bytes("Cbor")).unwrap_or_else(|| panic!("cbor {line}"));
                    assert_eq!(m, c);
                    o.clear();
                    assert!(crate::named::cbor::write(&m, &mut o));
                    assert_eq!(crate::named::cbor::read::<crate::named::$t>(&o).unwrap(), m);
                    n += 1;
                }};
            }
            match x["Name"].as_str().unwrap() {
                "ListenUp" => check!(ListenUp),
                "ListenDown" => check!(ListenDown),
                "SpeakUp" => check!(SpeakUp),
                "SpeakDown" => check!(SpeakDown),
                "ShowStateRequest" => check!(ShowStateRequest),
                _ => {}
            }
        }
        assert!(n > 50, "only {n} messages");
        println!("checked {n}");
    }
}
