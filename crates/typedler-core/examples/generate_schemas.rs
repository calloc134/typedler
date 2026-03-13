use std::{fs, path::PathBuf};

use typedler_core::schema_documents;

fn main() -> std::io::Result<()> {
    let schema_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    fs::create_dir_all(&schema_dir)?;

    for document in schema_documents() {
        fs::write(schema_dir.join(document.file_name), document.contents)?;
    }

    Ok(())
}
