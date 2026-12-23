//! Prints the size of a CoAP packet with OSCORE, for messages of the given sizes. IP and UDP headers are not included.
//!
//! The packet is a live message in the draft format: a call number, a message number, and the message.
use vap_bench_core::{coap::*, oscore::Context};

fn main() {
    for size in std::env::args().skip(1) {
        let mut context = Context::new(&[1; 16], &[], Some(1), Some(2));
        let mut out = [0; 4096];
        // After 300 messages, the counter has two bytes, as it does for most of a conversation.
        for _ in 0..300 {
            let _ = context.request(&mut out, (NON, 1, &[0; 2]), |_| Ok(()), |w| w.bytes(&[POST]));
        }
        // Call 5, and message 300 of kind 0, as varints.
        let mut content = vec![5, 0xb0, 0x09];
        content.resize(3 + size.parse::<usize>().expect("a size in bytes"), 0);
        let (n, _) = context
            .request(&mut out, (NON, 1, &[0; 2]), |_| Ok(()), |w| {
                w.bytes(&[POST])?;
                w.option(OPT_URI_PATH, b"u")?;
                w.option(OPT_NO_RESPONSE, &[2])?;
                w.payload(&content)
            })
            .expect("fits");
        println!("{n}");
    }
}
