use napi::Error;
use napi_derive::napi;

#[napi(js_name = "analyzeRequestJson")]
pub fn analyze_request_json(request_json: String) -> napi::Result<String> {
    typedler_core::analyze_request_json(&request_json)
        .map_err(|error| Error::from_reason(error.to_string()))
}
