use std::path::PathBuf;

pub async fn open_file_dialog() -> Result<(PathBuf, String), String> {
    let file = rfd::AsyncFileDialog::new()
        .set_title("Open Text File")
        .pick_file()
        .await
        .ok_or_else(|| String::from("Open canceled"))?;

    let path = file.path().to_path_buf();
    let contents = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("Failed to read file: {e}"))?;

    Ok((path, contents))
}

pub async fn save_file_dialog(
    contents: String,
    title: impl Into<String>,
    default_name: impl Into<String>,
) -> Result<PathBuf, String> {
    let file = rfd::AsyncFileDialog::new()
        .set_title(title)
        .set_file_name(default_name)
        .save_file()
        .await
        .ok_or_else(|| String::from("Save canceled"))?;

    write_file(file.path().to_path_buf(), contents).await
}

pub async fn export_file_dialog(contents: String) -> Result<PathBuf, String> {
    let file = rfd::AsyncFileDialog::new()
        .set_title("Export Document")
        .set_file_name("export.md")
        .add_filter("Markdown", &["md"])
        .add_filter("Plain Text", &["txt"])
        .add_filter("HTML", &["html"])
        .save_file()
        .await
        .ok_or_else(|| String::from("Export canceled"))?;

    let path = file.path().to_path_buf();

    // Format output based on chosen export extension
    let formatted = match path.extension().and_then(|e| e.to_str()) {
        Some("html") => format!(
            "<!DOCTYPE html>\n<html>\n<body>\n<pre>{}</pre>\n</body>\n</html>",
            contents.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        ),
        _ => contents,
    };

    write_file(path, formatted).await
}

pub async fn write_file(path: PathBuf, contents: String) -> Result<PathBuf, String> {
    tokio::fs::write(&path, contents)
        .await
        .map_err(|e| format!("Write error: {e}"))?;
    Ok(path)
}
