//! XML responses for Laravel for Rust.
use laravel::http::{HeaderValue, Response, header};
pub use laravel_rust_xml_core::*;

/// Render UTF-8 XML for a Laravel route.
pub fn response(service: &Service, root: &str, value: impl Into<Value>) -> Result<Response> {
    let mut response = Response::new(service.write(root, value)?);
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/xml; charset=utf-8"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}
