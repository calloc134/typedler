use schemars::{schema_for, JsonSchema};
use serde::Serialize;

use crate::{AnalyzeRequest, AnalyzeResponse, DiagnosticCategory, SqlIr};

pub struct SchemaDocument {
    pub file_name: &'static str,
    pub contents: String,
}

#[must_use]
pub fn schema_documents() -> Vec<SchemaDocument> {
    vec![
        SchemaDocument {
            file_name: "analyze-request.schema.json",
            contents: render_schema::<AnalyzeRequest>(),
        },
        SchemaDocument {
            file_name: "analyze-response.schema.json",
            contents: render_schema::<AnalyzeResponse>(),
        },
        SchemaDocument {
            file_name: "diagnostic-category.schema.json",
            contents: render_schema::<DiagnosticCategory>(),
        },
        SchemaDocument {
            file_name: "sql-ir.schema.json",
            contents: render_schema::<SqlIr>(),
        },
    ]
}

fn render_schema<T>() -> String
where
    T: JsonSchema + Serialize,
{
    let schema = schema_for!(T);
    let mut rendered =
        serde_json::to_string_pretty(&schema).expect("schema rendering must succeed");
    rendered.push('\n');
    rendered
}
