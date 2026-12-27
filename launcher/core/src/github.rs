//! Downloads from GitHub, and from nowhere else.

use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    header,
};

fn allowed_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.host_str().is_some_and(|host| {
            matches!(
                host,
                "api.github.com"
                    | "github.com"
                    | "codeload.github.com"
                    | "objects.githubusercontent.com"
                    | "release-assets.githubusercontent.com"
            )
        })
}

pub(crate) fn client(timeout: Duration) -> Result<Client> {
    Client::builder()
        .user_agent(concat!("VIbe-launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() > 8 || !allowed_url(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .context("Preparing the download")
}

pub(crate) fn get(client: &Client, url: &str) -> Result<Response> {
    get_newer(client, url, None)
}

/// As [`get`], answered with "not modified" if `etag` is still current.
pub(crate) fn get_newer(client: &Client, url: &str, etag: Option<&str>) -> Result<Response> {
    let parsed = reqwest::Url::parse(url).context("Invalid download address")?;
    ensure!(allowed_url(&parsed), "The launcher only downloads this from GitHub");
    let mut request = client
        .get(parsed)
        .header(header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(etag) = etag {
        request = request.header(header::IF_NONE_MATCH, etag);
    }
    let response = request
        .send()
        .context("Reaching GitHub")?;
    ensure!(
        allowed_url(response.url()),
        "GitHub sent the download somewhere else"
    );
    let status = response.status();
    if status == StatusCode::FORBIDDEN || status == StatusCode::TOO_MANY_REQUESTS {
        let left = response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|v| v.to_str().ok());
        if left == Some("0") || status == StatusCode::TOO_MANY_REQUESTS {
            bail!("GitHub's hourly limit for this PC is used up. Try again later.");
        }
    }
    if status == StatusCode::NOT_FOUND {
        bail!("GitHub has no such release or repository");
    }
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_hosts_are_allowed() {
        let ok = |u: &str| allowed_url(&reqwest::Url::parse(u).unwrap());
        assert!(ok("https://api.github.com/repos/o/r/releases/latest"));
        assert!(ok("https://codeload.github.com/o/r/zip/abc"));
        assert!(!ok("http://github.com/o/r"));
        assert!(!ok("https://github.com.evil.example/x"));
        assert!(!ok("https://github.com:8443/x"));
    }
}
