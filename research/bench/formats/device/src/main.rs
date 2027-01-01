//! Reads and writes a satellite's messages, so that the linker keeps the code for them. It is built, not run.
#![no_std]
#![no_main]
#![allow(unused_imports)]

use core::{hint::black_box, mem::size_of};
use heapless::Vec;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}

/// The linker's file shows the sizes of these, so the script can read a type's size without running anything.
macro_rules! sizes {
    ($($name:ident = $t:ty;)*) => { $(#[used] #[no_mangle] static $name: [u8; size_of::<$t>()] = [1; size_of::<$t>()];)* };
}

macro_rules! satellite {
    ($m:path, $read:path, $write:path) => {{
        use $m as m;
        let input = black_box(&[0u8; 1500][..]);
        let mut out = Vec::<u8, 1500>::new();
        // Reading and then writing would need a satellite to write what it only reads, so these are separate.
        black_box($read(input).map(|x: m::ListenDown| black_box(x)));
        black_box($read(input).map(|x: m::SpeakDown| black_box(x)));
        black_box($read(input).map(|x: m::ShowStateRequest| black_box(x)));
        let up: &m::ListenUp = unsafe { &*black_box(core::ptr::NonNull::dangling().as_ptr()) };
        black_box($write(up, &mut out));
        let up: &m::SpeakUp = unsafe { &*black_box(core::ptr::NonNull::dangling().as_ptr()) };
        black_box($write(up, &mut out));
        black_box(&out);
    }};
}

#[cfg(feature = "protobuf")]
sizes! { SIZE_LISTEN_DOWN = vap_formats_device::protobuf::ListenDown; SIZE_SPEAK_DOWN = vap_formats_device::protobuf::SpeakDown; SIZE_LISTEN_UP = vap_formats_device::protobuf::ListenUp; }
#[cfg(any(feature = "json", feature = "cbor"))]
sizes! { SIZE_LISTEN_DOWN = vap_formats_device::named::ListenDown; SIZE_SPEAK_DOWN = vap_formats_device::named::SpeakDown; SIZE_LISTEN_UP = vap_formats_device::named::ListenUp; }
#[cfg(feature = "oscore")]
sizes! { SIZE_OSCORE = vap_bench_core::oscore::Context; }

#[no_mangle]
pub extern "C" fn _start() -> ! {
    #[cfg(feature = "protobuf")]
    satellite!(vap_formats_device::protobuf, vap_formats_device::protobuf::read, vap_formats_device::protobuf::write);
    #[cfg(feature = "json")]
    satellite!(vap_formats_device::named, vap_formats_device::named::json::read, vap_formats_device::named::json::write);
    #[cfg(feature = "cbor")]
    satellite!(vap_formats_device::named, vap_formats_device::named::cbor::read, vap_formats_device::named::cbor::write);
    #[cfg(feature = "oscore")]
    {
        use vap_bench_core::{coap::*, oscore::Context};
        let mut out = [0u8; 1200];
        let mut c = Context::new(black_box(&[1; 16]), black_box(&[2; 8]), black_box(Some(1)), black_box(Some(2)));
        let sealed = c.request(&mut out, (black_box(1), 1, &[1]), |_| Ok(()), |w| w.bytes(black_box(&[0; 1024])));
        if let Ok((n, _)) = sealed {
            if let Ok(m) = Message::parse(&out[..n]) {
                black_box(c.open_request(&m, &mut [0u8; 1200]).is_ok());
            }
        }
    }
    #[cfg(not(any(feature = "protobuf", feature = "json", feature = "cbor", feature = "oscore")))]
    {
        // The same buffers and copies, with no format.
        let mut out = Vec::<u8, 1500>::new();
        black_box(out.extend_from_slice(black_box(&[0u8; 1500])).is_ok());
        black_box(&out);
    }
    loop {}
}
