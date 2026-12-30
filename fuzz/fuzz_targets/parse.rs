#![no_main]
use laravel_rust_xml_core::Service;
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = Service::new().parse(data);
});
