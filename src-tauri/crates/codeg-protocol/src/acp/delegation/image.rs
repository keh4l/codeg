//! Shared image-generation result wire. The MCP companion and Cursor's
//! result backfill both use this renderer so their result text stays identical.

use serde_json::{json, Value};

/// `image_generate` / `image_get_result`: one line per job, plus the preview
/// image of each finished one that has it. No `structuredContent`: Codex shows
/// the model only that when it is present, and would drop the image.
pub fn render_image_jobs(outcome: &Value) -> Value {
    if let Some(error) = outcome.get("error").and_then(Value::as_str) {
        return json!({
            "content": [{ "type": "text", "text": error }],
            "isError": true,
        });
    }
    let jobs = outcome
        .get("jobs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    let mut images: Vec<Value> = Vec::new();
    let mut running: Vec<String> = Vec::new();
    let mut failed = 0usize;
    for job in &jobs {
        let job_id = job
            .get("job_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let secs = job
            .get("elapsed_ms")
            .and_then(Value::as_u64)
            .map(|ms| format!("{:.1} s", ms as f64 / 1000.0))
            .unwrap_or_default();
        match job.get("status").and_then(Value::as_str) {
            Some("completed") => {
                let path = job.get("path").and_then(Value::as_str).unwrap_or_default();
                let mut detail = Vec::new();
                if let (Some(w), Some(h)) = (
                    job.get("width").and_then(Value::as_u64),
                    job.get("height").and_then(Value::as_u64),
                ) {
                    detail.push(format!("{w}x{h}"));
                }
                if let Some(mime) = job.get("mime_type").and_then(Value::as_str) {
                    detail.push(mime.to_string());
                }
                if let Some(model) = job.get("model").and_then(Value::as_str) {
                    match job.get("service").and_then(Value::as_str) {
                        Some(service) if !service.is_empty() => {
                            detail.push(format!("{model} via {service}"))
                        }
                        _ => detail.push(model.to_string()),
                    }
                }
                if !secs.is_empty() {
                    detail.push(secs.clone());
                }
                let mut line = format!(
                    "Image saved to {path} ({}). job_id={job_id}",
                    detail.join(", ")
                );
                if let Some(revised) = job
                    .get("revised_prompt")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                {
                    line.push_str(&format!("\nThe service rewrote the prompt as: {revised}"));
                }
                if let Some(note) = job.get("note").and_then(Value::as_str) {
                    line.push_str(&format!("\n{note}"));
                }
                lines.push(line);
                if let Some(preview) = job.get("preview") {
                    if let (Some(data), Some(mime)) = (
                        preview.get("data").and_then(Value::as_str),
                        preview.get("mime_type").and_then(Value::as_str),
                    ) {
                        images.push(json!({ "type": "image", "data": data, "mimeType": mime }));
                    }
                }
            }
            Some("failed") => {
                failed += 1;
                let error = job
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown error");
                lines.push(format!(
                    "Image generation failed (job_id={job_id}): {error}"
                ));
            }
            Some("running") => {
                running.push(job_id.to_string());
                lines.push(format!(
                    "Still generating (job_id={job_id}{}).",
                    if secs.is_empty() {
                        String::new()
                    } else {
                        format!(", {secs} so far")
                    }
                ));
            }
            _ => {
                failed += 1;
                lines.push(format!(
                    "Unknown job_id {job_id}: it was never started here, or its result is no \
                     longer kept."
                ));
            }
        }
    }
    if !running.is_empty() {
        let ids = serde_json::to_string(&running).unwrap_or_default();
        lines.push(format!(
            "Call image_get_result with job_ids {ids} to wait for the rest; do not start the \
             same image again. While you are only waiting, do not message the user about it."
        ));
    }
    let mut content = vec![json!({ "type": "text", "text": lines.join("\n") })];
    content.extend(images);
    json!({
        "content": content,
        "isError": !jobs.is_empty() && failed == jobs.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finished_image_gives_path_and_preview_without_structured_content() {
        let rendered = render_image_jobs(&json!({ "jobs": [{
            "job_id": "img-1", "status": "completed", "elapsed_ms": 38_200,
            "path": "/work/hero.png", "width": 1536, "height": 1024,
            "mime_type": "image/png", "model": "gpt-image-2", "service": "OpenAI",
            "preview": { "data": "AAAA", "mime_type": "image/jpeg" }
        }]}));
        assert_eq!(rendered["isError"], false);
        assert!(rendered.get("structuredContent").is_none());
        let text = rendered["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("/work/hero.png"));
        assert!(text.contains("1536x1024"));
        assert!(text.contains("job_id=img-1"));
        assert_eq!(rendered["content"][1]["type"], "image");
        assert_eq!(rendered["content"][1]["mimeType"], "image/jpeg");
    }

    #[test]
    fn running_image_points_at_image_get_result() {
        let rendered = render_image_jobs(&json!({ "jobs": [{
            "job_id": "img-2", "status": "running", "elapsed_ms": 20_000
        }]}));
        assert_eq!(rendered["isError"], false);
        let text = rendered["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("job_id=img-2"));
        assert!(text.contains("image_get_result"));
        assert!(text.contains("[\"img-2\"]"));
    }

    #[test]
    fn all_failed_is_an_error() {
        let rendered = render_image_jobs(&json!({ "jobs": [{
            "job_id": "img-3", "status": "failed", "error": "400: bad prompt"
        }]}));
        assert_eq!(rendered["isError"], true);
        let rendered = render_image_jobs(&json!({ "error": "not configured" }));
        assert_eq!(rendered["isError"], true);
    }
}
