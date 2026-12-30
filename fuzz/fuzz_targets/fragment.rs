#![no_main]
use laravel_rust_xml_core::{Service, Value};
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &str| {
    let _ = Service::new().write("r", Value::XmlFragment(data.to_owned()));
});
