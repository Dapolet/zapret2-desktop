use std::time::{Duration, Instant};

use crate::ipc::ProbeResult;

/// Tiny HTTP probe used by the Doctor, the auto-tuner and the UI's "is it
/// actually working?" button.
pub async fn probe_url(target: &str, timeout_ms: u64) -> ProbeResult {
    let target = normalize_target(target);
    let client = match reqwest::Client::builder()
        .user_agent(format!("zapret2-desktop/{}", crate::version()))
        .timeout(Duration::from_millis(timeout_ms.clamp(500, 60_000)))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
    {
        Ok(client) => client,
        Err(err) => {
            return ProbeResult {
                target,
                ok: false,
                status: None,
                latency_ms: 0,
                detail: err.to_string(),
            }
        }
    };

    let started = Instant::now();
    match client.get(&target).send().await {
        Ok(response) => {
            let status = response.status();
            let latency = started.elapsed().as_millis() as u64;
            ProbeResult {
                target,
                ok: status.is_success(),
                status: Some(status.as_u16()),
                latency_ms: latency,
                detail: status
                    .canonical_reason()
                    .unwrap_or("unknown status")
                    .to_string(),
            }
        }
        Err(err) => ProbeResult {
            target,
            ok: false,
            status: None,
            latency_ms: started.elapsed().as_millis() as u64,
            detail: err.to_string(),
        },
    }
}

fn normalize_target(target: &str) -> String {
    let trimmed = target.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_missing_scheme() {
        assert_eq!(normalize_target("youtube.com"), "https://youtube.com");
        assert_eq!(normalize_target("http://example.com"), "http://example.com");
    }
}
